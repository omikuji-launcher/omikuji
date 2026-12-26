use crate::launch::{
    EnvPurpose, ProtonVerb, WineVariant, build_env, resolve_prefix, resolve_wine_exe, wine_command,
};
use crate::library::Game;
use crate::store::steam::local::with_steam_wine;
use crate::template_vars::TemplateVars;
use crate::{process, runners};
use anyhow::{Result, anyhow, bail};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{LazyLock, Mutex, MutexGuard};

static STARTING: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);

fn starting() -> MutexGuard<'static, HashSet<String>> {
    STARTING.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct StartGuard {
    key: String,
}

impl Drop for StartGuard {
    fn drop(&mut self) {
        starting().remove(&self.key);
    }
}

fn start_key(game_id: &str, tool: &str) -> String {
    format!("{}:{}", game_id, tool)
}

pub fn is_starting(game_id: &str, tool: &str) -> bool {
    starting().contains(&start_key(game_id, tool))
}

pub fn try_start(game_id: &str, tool: &str) -> Option<StartGuard> {
    let key = start_key(game_id, tool);
    starting()
        .insert(key.clone())
        .then(move || StartGuard { key })
}

#[derive(Debug, Clone)]
pub enum WineTool {
    Winecfg,
    Winetricks,
    WinetricksVerbs(Vec<String>),
    Regedit,
    Cmd,
    Explorer,
    RunExe(PathBuf),
    Wineboot,
    // wineserver -k (or wineboot -k for proton). useful when a crashed game leaves wineserver running (took it from lutris).
    KillWineserver,
    Custom(Vec<String>),
}

impl WineTool {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "winecfg" => Self::Winecfg,
            "winetricks" => Self::Winetricks,
            "regedit" => Self::Regedit,
            "cmd" => Self::Cmd,
            "explorer" => Self::Explorer,
            "kill" | "killwineserver" => Self::KillWineserver,
            _ => return None,
        })
    }

    pub fn from_command_line(line: &str) -> Option<Self> {
        let tokens: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        (!tokens.is_empty()).then_some(Self::Custom(tokens))
    }

    fn is_winetricks(&self) -> bool {
        match self {
            Self::Winetricks | Self::WinetricksVerbs(_) => true,
            Self::Custom(args) => args.first().is_some_and(|a| a == "winetricks"),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RunTarget {
    Exe(PathBuf),
    Uri(String),
}

impl RunTarget {
    pub fn parse(arg: &str) -> Self {
        match reqwest::Url::parse(arg) {
            Ok(url) if url.scheme() == "file" => {
                Self::Exe(url.to_file_path().unwrap_or_else(|_| PathBuf::from(arg)))
            }
            Ok(url) if url.scheme().len() > 1 => Self::Uri(arg.to_string()),
            _ => Self::Exe(PathBuf::from(arg)),
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::Exe(path) => path
                .file_name()
                .map_or_else(|| path.to_string_lossy(), |n| n.to_string_lossy())
                .into_owned(),
            Self::Uri(uri) => {
                let scheme = uri.split_once(':').map_or(uri.as_str(), |(s, _)| s);
                format!("{scheme} link")
            }
        }
    }

    pub fn tool(&self) -> WineTool {
        match self {
            Self::Exe(path) => WineTool::RunExe(path.clone()),
            // wine /start apparntly cant handle long arguments lol
            Self::Uri(uri) => WineTool::Custom(vec![
                "rundll32".into(),
                "url.dll,FileProtocolHandler".into(),
                uri.clone(),
            ]),
        }
    }
}

pub enum Invoked {
    Spawned,
    StoppedPrefix,
}

pub fn run(game: &Game, tool: WineTool) -> Result<Child> {
    let mut cmd = build_wine_command(game, &tool)?;
    cmd.spawn()
        .map_err(|e| anyhow!("failed to spawn wine tool: {}", e))
}

pub fn invoke(game: &Game, tool: WineTool) -> Result<Invoked> {
    if matches!(tool, WineTool::KillWineserver) {
        let effective = with_steam_wine(game)?;
        process::stop_prefix(&resolve_prefix(effective.as_ref().unwrap_or(game)));
        return Ok(Invoked::StoppedPrefix);
    }
    run(game, tool).map(|_| Invoked::Spawned)
}

pub fn run_streamed<F: FnMut(&str)>(game: &Game, tool: WineTool, mut on_line: F) -> Result<()> {
    let mut cmd = build_wine_command(game, &tool)?;
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| anyhow!("failed to spawn wine tool: {}", e))?;
    for line in output_lines(&mut child) {
        on_line(&line);
    }
    let status = child.wait()?;
    if !status.success() {
        anyhow::bail!("{:?} exited with {}", tool, status);
    }
    Ok(())
}

pub fn run_detached<L, D>(game: Game, tool: WineTool, on_line: L, on_done: D)
where
    L: FnMut(&str) + Send + 'static,
    D: FnOnce(bool, String) + Send + 'static,
{
    std::thread::spawn(move || {
        let (ok, err) = match run_streamed(&game, tool, on_line) {
            Ok(_) => (true, String::new()),
            Err(e) => (false, e.to_string()),
        };
        on_done(ok, err);
    });
}

pub fn output_lines(child: &mut Child) -> Receiver<String> {
    let (tx, rx) = channel();
    if let Some(out) = child.stdout.take() {
        pipe_lines(out, tx.clone());
    }
    if let Some(err) = child.stderr.take() {
        pipe_lines(err, tx);
    }
    rx
}

fn pipe_lines<R: std::io::Read + Send + 'static>(reader: R, tx: Sender<String>) {
    std::thread::spawn(move || {
        use std::io::BufRead;
        for line in std::io::BufReader::new(reader)
            .lines()
            .map_while(Result::ok)
        {
            let _ = tx.send(line);
        }
    });
}

pub fn build_wine_command(game: &Game, tool: &WineTool) -> Result<Command> {
    let effective = with_steam_wine(game)?;
    let g: &Game = effective.as_ref().unwrap_or(game);

    runners::ensure_latest_blocking(&g.wine.version)?;
    let variant = WineVariant::from_version(&g.wine.version);
    let wine_exe = resolve_wine_exe(variant, &g.wine.version)?;
    let mut env = build_env(g, variant, &wine_exe, EnvPurpose::Tool);

    // fuck this shit lmao
    if tool.is_winetricks()
        && let Some(bundle) = staged_ca_bundle()
    {
        let b = bundle.to_string_lossy().into_owned();
        env.insert("CURL_CA_BUNDLE".to_string(), b.clone());
        env.insert("SSL_CERT_FILE".to_string(), b);
    }

    let (program, args) = build_command(tool, variant, &wine_exe)?;

    let vars = TemplateVars::for_game(g);
    let env = vars.expand_env(env);
    let args: Vec<String> = args.into_iter().map(|a| vars.expand(&a)).collect();

    let verb = (variant == WineVariant::Proton)
        .then(|| ProtonVerb::for_prefix(&resolve_prefix(g), ProtonVerb::Run));
    let cmd = wine_command(&program, &env, variant, verb, &args);

    tracing::debug!("{:?} :: {} {}", tool, program.display(), args.join(" "));
    Ok(cmd)
}

fn build_command(
    tool: &WineTool,
    variant: WineVariant,
    wine_exe: &Path,
) -> Result<(PathBuf, Vec<String>)> {
    match tool {
        WineTool::Winecfg => Ok((wine_exe.to_path_buf(), vec!["winecfg".into()])),
        WineTool::Regedit => Ok((wine_exe.to_path_buf(), vec!["regedit".into()])),
        WineTool::Cmd => Ok((wine_exe.to_path_buf(), vec!["wineconsole".into()])),
        WineTool::Explorer => Ok((wine_exe.to_path_buf(), vec!["explorer".into()])),
        WineTool::RunExe(path) => Ok((
            wine_exe.to_path_buf(),
            vec![path.to_string_lossy().into_owned()],
        )),
        WineTool::Wineboot => Ok((wine_exe.to_path_buf(), vec!["wineboot".into(), "-u".into()])),
        WineTool::Winetricks => {
            if variant == WineVariant::Proton {
                // umu-run ships its own winetricks verb apparently
                Ok((
                    wine_exe.to_path_buf(),
                    vec!["winetricks".into(), "--gui".into()],
                ))
            } else {
                let wt = find_winetricks()?;
                Ok((wt, vec!["--gui".into()]))
            }
        }
        WineTool::WinetricksVerbs(verbs) => {
            let mut args = vec!["-q".to_string()];
            args.extend(verbs.iter().cloned());
            if variant == WineVariant::Proton {
                let mut a = vec!["winetricks".to_string()];
                a.extend(args);
                Ok((wine_exe.to_path_buf(), a))
            } else {
                Ok((find_winetricks()?, args))
            }
        }
        WineTool::Custom(args) => match args.split_first() {
            Some((first, rest)) if first == "winetricks" => {
                if variant == WineVariant::Proton {
                    Ok((wine_exe.to_path_buf(), args.clone()))
                } else {
                    Ok((find_winetricks()?, rest.to_vec()))
                }
            }
            _ => Ok((wine_exe.to_path_buf(), args.clone())),
        },
        WineTool::KillWineserver => bail!("stopping a prefix is not a wine command"),
    }
}

fn ca_bundle() -> Option<PathBuf> {
    for candidate in [
        "/etc/ssl/certs/ca-certificates.crt",
        "/etc/pki/tls/certs/ca-bundle.crt",
        "/etc/ssl/cert.pem",
        "/etc/ssl/ca-bundle.pem",
    ] {
        let path = Path::new(candidate);
        if path.exists() {
            return Some(fs_err::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()));
        }
    }
    None
}

fn staged_ca_bundle() -> Option<PathBuf> {
    let src = ca_bundle()?;
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache")
        });
    let dir = cache.join("mitsuki");
    if fs_err::create_dir_all(&dir).is_err() {
        return Some(src);
    }
    let dst = dir.join("ca-bundle.crt");
    let _ = fs_err::remove_file(&dst);
    match fs_err::copy(&src, &dst) {
        Ok(_) => Some(dst),
        Err(_) => Some(src),
    }
}

fn find_winetricks() -> Result<PathBuf> {
    if let Ok(output) = Command::new("which").arg("winetricks").output()
        && output.status.success()
    {
        let p = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !p.is_empty() {
            return Ok(PathBuf::from(p));
        }
    }
    let bundled = crate::runtime_dir().join("winetricks");
    if bundled.exists() {
        return Ok(bundled);
    }
    anyhow::bail!(
        "winetricks not found. install via your distro (package 'winetricks') \
         or drop the script at {}",
        crate::runtime_dir().join("winetricks").display()
    )
}
