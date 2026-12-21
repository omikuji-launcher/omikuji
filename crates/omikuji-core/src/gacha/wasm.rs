use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result, anyhow, bail};
use futures_util::StreamExt;
use omikuji_module::folder::{Check, Entry, FileRead};
use omikuji_module::http::{Method as HttpMethod, Request, Response};
use omikuji_module_host::{Host, Limits, Module, Runtime};
use reqwest::Method;
use tokio::runtime::Handle;

use super::checksum;
use crate::fs_util::{sanitize_rel, write_atomic};
use crate::http;
use crate::{cache_dir, gachas_dir};

const FETCH_TIMEOUT: Duration = Duration::from_secs(60);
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

pub struct ModuleHost {
    name: String,
    root: Option<PathBuf>,
    runtime: Option<Handle>,
}

impl ModuleHost {
    pub fn new(name: &str, root: Option<&Path>, runtime: Option<Handle>) -> Self {
        Self {
            name: name.to_string(),
            root: root.map(Path::to_path_buf),
            runtime,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    fn root(&self) -> Result<&Path> {
        self.root.as_deref().context("no game folder to look at")
    }
}

impl Host for ModuleHost {
    fn fetch(&self, request: Request) -> Result<Response> {
        let runtime = self
            .runtime
            .as_ref()
            .context("this question can't reach the network")?;
        runtime.block_on(fetch(request))
    }

    fn read_game_file(&self, read: FileRead) -> Result<Option<Vec<u8>>> {
        read_inside(self.root()?, &read)
    }

    fn list_game_dir(&self, path: &str) -> Result<Option<Vec<Entry>>> {
        list_inside(self.root()?, path)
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
        bail!("{path} leads outside the game folder");
    }
    Ok(Some(real))
}

fn read_inside(root: &Path, read: &FileRead) -> Result<Option<Vec<u8>>> {
    let Some(real) = inside(root, &read.path)?.filter(|real| real.is_file()) else {
        return Ok(None);
    };
    let mut file = fs_err::File::open(real)?;
    let (start, len) = match read.range {
        Some(range) => (range.start, range.len),
        None => (0, file.metadata()?.len()),
    };
    if len > MAX_BODY as u64 {
        bail!("{} asks for more than {MAX_BODY} bytes", read.path);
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
            })
        })
        .collect();
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Some(entries))
}

async fn fetch(request: Request) -> Result<Response> {
    if !request.url.starts_with("https://") {
        bail!("modules can only fetch https urls, not {}", request.url);
    }
    let method = match request.method {
        HttpMethod::Get => Method::GET,
        HttpMethod::Post => Method::POST,
    };
    let mut builder = http::client()
        .request(method, &request.url)
        .timeout(FETCH_TIMEOUT)
        .body(request.body);
    for (name, value) in &request.headers {
        builder = builder.header(name, value);
    }
    let response = builder.send().await?;
    let status = response.status().as_u16();
    let mut body = Vec::new();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        body.extend_from_slice(&chunk?);
        if body.len() > MAX_BODY {
            bail!("{} sent more than {MAX_BODY} bytes", request.url);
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
    use omikuji_module::folder::FileRead;
    use tempfile::tempdir;

    #[test]
    fn stays_inside_the_game() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().join("game");
        fs_err::create_dir_all(root.join("data")).unwrap();
        fs_err::write(root.join("data/list"), "ok").unwrap();
        fs_err::write(tmp.path().join("secret"), "no").unwrap();
        symlink(tmp.path().join("secret"), root.join("link")).unwrap();

        let read = |path: &str| {
            let read = FileRead {
                path: path.to_string(),
                range: None,
            };
            read_inside(&root, &read)
        };
        assert_eq!(read("data/list").unwrap().unwrap(), b"ok");
        assert!(read("missing").unwrap().is_none());
        assert!(read("../secret").unwrap().is_none());
        assert!(read("link").is_err());
        assert_eq!(list_inside(&root, "data").unwrap().unwrap().len(), 1);
        assert!(list_inside(&root, "data/list").unwrap().is_none());
        assert!(list_inside(&root, "link").is_err());
    }
}
