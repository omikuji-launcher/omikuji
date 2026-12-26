use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, anyhow, bail};
use futures_util::StreamExt;
use mitsuki_module::folder::{Check, Entry, FileRead};
use mitsuki_module::http::{Method as HttpMethod, Request, Response, without_query};
use mitsuki_module::plan::Range;
use mitsuki_module::user_folder;
use mitsuki_module_host::{Host, Limits, Module, Runtime};
use reqwest::Method;
use tokio::runtime::Handle;
use tokio::time::sleep;

use super::checksum;
use super::endpoints::{Reply, ReplyLog};
use crate::fs_util::{sanitize_rel, write_atomic};
use crate::http;
use crate::{cache_dir, gachas_dir};

const FETCH_TIMEOUT: Duration = Duration::from_secs(60);
const MAX_WAIT_MS: u64 = 10_000;
const MAX_BODY: usize = 64 << 20;

type Loaded = HashMap<PathBuf, (SystemTime, Arc<Module>)>;

static RUNTIME: LazyLock<Result<Runtime, String>> = LazyLock::new(|| {
    Runtime::new(Limits::default(), Some(&cache_dir().join("wasm"))).map_err(|e| format!("{e:#}"))
});
static LOADED: LazyLock<Mutex<Loaded>> = LazyLock::new(Mutex::default);

pub fn module_path(name: &str) -> Result<PathBuf> {
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
    {
        bail!("'{name}' is not a module name");
    }
    Ok(gachas_dir().join("modules").join(format!("{name}.wasm")))
}

fn compile(wasm: &[u8]) -> Result<Arc<Module>> {
    let runtime = RUNTIME.as_ref().map_err(|e| anyhow!(e.clone()))?;
    runtime.load(wasm).map(Arc::new)
}

pub fn load(name: &str) -> Result<Arc<Module>> {
    let path = module_path(name)?;
    let modified = fs_err::metadata(&path)?.modified()?;
    let cached = LOADED.lock().unwrap().get(&path).cloned();
    if let Some((seen, module)) = cached
        && seen == modified
    {
        return Ok(module);
    }
    let module = compile(&fs_err::read(&path)?)?;
    remember(path, modified, module.clone());
    Ok(module)
}

pub fn store(name: &str, wasm: &[u8]) -> Result<()> {
    let path = module_path(name)?;
    let module = compile(wasm)?;
    if fs_err::read(&path).ok().as_deref() != Some(wasm) {
        write_atomic(&path, wasm)?;
    }
    remember(path.clone(), fs_err::metadata(&path)?.modified()?, module);
    Ok(())
}

fn remember(path: PathBuf, modified: SystemTime, module: Arc<Module>) {
    LOADED.lock().unwrap().insert(path, (modified, module));
}

#[derive(Clone)]
pub struct ModuleHost {
    name: String,
    root: Option<PathBuf>,
    user_folder: Option<PathBuf>,
    runtime: Option<Handle>,
    replies: Option<ReplyLog>,
}

impl ModuleHost {
    pub fn new(name: &str, root: Option<&Path>, runtime: Option<Handle>) -> Self {
        Self {
            name: name.to_string(),
            root: root.map(Path::to_path_buf),
            user_folder: None,
            runtime,
            replies: None,
        }
    }

    pub fn with_user_folder(mut self, user_folder: Option<PathBuf>) -> Self {
        self.user_folder = user_folder;
        self
    }

    pub fn with_reply_log(mut self, replies: Option<ReplyLog>) -> Self {
        self.replies = replies;
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    fn root(&self) -> Result<&Path> {
        self.root.as_deref().context("no game folder to look at")
    }

    fn locate<'a>(&self, path: &'a str) -> Result<(&Path, &'a str)> {
        match path.strip_prefix(user_folder::MARKER) {
            Some(path) => {
                let root = self.user_folder.as_deref();
                Ok((root.context("no user folder to look at")?, path))
            }
            None => Ok((self.root()?, path)),
        }
    }
}

impl Host for ModuleHost {
    fn fetch(&self, request: Request) -> Result<Response> {
        let runtime = self
            .runtime
            .as_ref()
            .context("this question can't reach the network")?;
        runtime.block_on(fetch(request, self.replies.as_ref()))
    }

    fn read_game_file(&self, read: FileRead) -> Result<Option<Vec<u8>>> {
        let (root, path) = self.locate(&read.path)?;
        read_inside(root, path, read.range)
    }

    fn list_game_dir(&self, path: &str) -> Result<Option<Vec<Entry>>> {
        let (root, path) = self.locate(path)?;
        list_inside(root, path)
    }

    fn game_file_matches(&self, check: Check) -> Result<Option<bool>> {
        let Some(real) = inside(self.root()?, &check.path)?.filter(|real| real.is_file()) else {
            return Ok(None);
        };
        checksum::matches(&real, &check.hash).map(Some)
    }

    fn log(&self, message: &str) {
        tracing::info!("[{}] {message}", self.name);
    }
}

fn inside(root: &Path, path: &str) -> Result<Option<PathBuf>> {
    let wanted = root.join(sanitize_rel(path));
    if !wanted.exists() {
        return Ok(None);
    }
    let real = fs_err::canonicalize(&wanted)?;
    if !real.starts_with(fs_err::canonicalize(root)?) {
        bail!("{path} leads outside its folder");
    }
    Ok(Some(real))
}

fn read_inside(root: &Path, path: &str, range: Option<Range>) -> Result<Option<Vec<u8>>> {
    let Some(real) = inside(root, path)?.filter(|real| real.is_file()) else {
        return Ok(None);
    };
    let mut file = fs_err::File::open(real)?;
    let (start, len) = match range {
        Some(range) => (range.start, range.len),
        None => (0, file.metadata()?.len()),
    };
    if len > MAX_BODY as u64 {
        bail!("{path} asks for more than {MAX_BODY} bytes");
    }
    file.seek(SeekFrom::Start(start))?;
    let mut body = Vec::new();
    file.take(len).read_to_end(&mut body)?;
    Ok(Some(body))
}

fn list_inside(root: &Path, path: &str) -> Result<Option<Vec<Entry>>> {
    let Some(real) = inside(root, path)?.filter(|real| real.is_dir()) else {
        return Ok(None);
    };
    let mut entries: Vec<Entry> = fs_err::read_dir(real)?
        .flatten()
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            Some(Entry {
                name: entry.file_name().into_string().ok()?,
                dir: meta.is_dir(),
                size: meta.len(),
                modified: meta
                    .modified()
                    .ok()
                    .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |at| at.as_secs()),
            })
        })
        .collect();
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Some(entries))
}

async fn fetch(request: Request, replies: Option<&ReplyLog>) -> Result<Response> {
    let address = without_query(&request.url).to_string();
    if !request.url.starts_with("https://") {
        bail!("modules can only fetch https urls, not {address}");
    }
    let method = match request.method {
        HttpMethod::Get => Method::GET,
        HttpMethod::Post => Method::POST,
    };
    sleep(Duration::from_millis(request.wait_ms.min(MAX_WAIT_MS))).await;
    let unreachable =
        |e: reqwest::Error| anyhow!(e.without_url()).context(format!("can't reach {address}"));
    let mut builder = http::client()
        .request(method, &request.url)
        .timeout(FETCH_TIMEOUT)
        .body(request.body);
    for (name, value) in &request.headers {
        builder = builder.header(name, value);
    }
    let sent = Instant::now();
    let answer = builder.send().await;
    if let Some(replies) = replies {
        replies.push(Reply {
            url: address.clone(),
            status: answer.as_ref().ok().map(|r| r.status().as_u16()),
            took: sent.elapsed(),
        });
    }
    let response = answer.map_err(unreachable)?;
    let status = response.status().as_u16();
    let mut body = Vec::new();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        body.extend_from_slice(&chunk.map_err(unreachable)?);
        if body.len() > MAX_BODY {
            bail!("{address} sent more than {MAX_BODY} bytes");
        }
    }
    Ok(Response {
        status,
        url: request.url,
        body,
    })
}

#[cfg(test)]
mod tests {
    use super::{list_inside, read_inside};
    use fs_err::os::unix::fs::symlink;
    use tempfile::tempdir;

    #[test]
    fn stays_inside_the_game() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().join("game");
        fs_err::create_dir_all(root.join("data")).unwrap();
        fs_err::write(root.join("data/list"), "ok").unwrap();
        fs_err::write(tmp.path().join("secret"), "no").unwrap();
        symlink(tmp.path().join("secret"), root.join("link")).unwrap();

        let read = |path: &str| read_inside(&root, path, None);
        assert_eq!(read("data/list").unwrap().unwrap(), b"ok");
        assert!(read("missing").unwrap().is_none());
        assert!(read("../secret").unwrap().is_none());
        assert!(read("link").is_err());
        assert_eq!(list_inside(&root, "data").unwrap().unwrap().len(), 1);
        assert!(list_inside(&root, "data/list").unwrap().is_none());
        assert!(list_inside(&root, "link").is_err());
    }
}
