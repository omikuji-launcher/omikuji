use std::cell::OnceCell;
use std::io::Write;
use std::path::PathBuf;
use std::time::SystemTime;

use anyhow::{Context, Result, anyhow};
use chrono::DateTime;
use flate2::read::ZlibDecoder;
use reqwest::blocking::Response;
use reqwest::{StatusCode, Url};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::{find_installed_info, gogdl_command, parse_credentials};
use crate::fs_util;
use crate::http::{self, ResponseExt};
use crate::launch::resolve_prefix;
use crate::library::Game;
use crate::prefixes::user_folder;
use crate::store::cloud_saves::{SaveCloud, SaveFolder, state_dir};

const CONTENT_SYSTEM: &str = "https://content-system.gog.com";
const REMOTE_CONFIG: &str = "https://remote-config.gog.com";
const CLOUD_STORAGE: &str = "https://cloudstorage.gog.com";
const CLIENT_FILE: &str = "gog-client.json";
const DELETED_FILE_HASH: &str = "aadd86936a80ee8a369579c3926f1b3c";

#[derive(Deserialize)]
struct Builds {
    items: Vec<Build>,
}

#[derive(Deserialize)]
struct Build {
    link: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BuildMeta {
    client_id: String,
    client_secret: String,
}

#[derive(Deserialize)]
struct RemoteConfig {
    content: Platforms,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Platforms {
    windows: Option<PlatformConfig>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlatformConfig {
    cloud_storage: Option<CloudStorage>,
}

#[derive(Deserialize)]
struct CloudStorage {
    enabled: bool,
    #[serde(default)]
    locations: Vec<Location>,
}

#[derive(Serialize, Deserialize)]
struct Location {
    name: String,
    location: String,
}

#[derive(Deserialize)]
struct CloudFile {
    name: String,
    hash: String,
    last_modified: String,
}

#[derive(Serialize, Deserialize)]
struct Client {
    id: String,
    secret: String,
    locations: Vec<Location>,
}

impl Client {
    fn load(app_id: &str) -> Result<Self> {
        fs_err::read(state_dir(app_id).join(CLIENT_FILE))
            .ok()
            .and_then(|raw| serde_json::from_slice(&raw).ok())
            .map_or_else(|| Self::fetch(app_id), Ok)
    }

    fn fetch(app_id: &str) -> Result<Self> {
        let builds: Builds = get_json(&format!(
            "{CONTENT_SYSTEM}/products/{app_id}/os/windows/builds?generation=2"
        ))?;
        let build = builds.items.first().context("GOG lists no builds")?;
        let packed = http::blocking_client()
            .get(&build.link)
            .send()?
            .check()?
            .bytes()?;
        let meta: BuildMeta = serde_json::from_reader(ZlibDecoder::new(&packed[..]))?;

        let config: RemoteConfig = get_json(&format!(
            "{REMOTE_CONFIG}/components/galaxy_client/clients/{}?component_version=2.0.45",
            meta.client_id
        ))?;
        let locations = config
            .content
            .windows
            .and_then(|windows| windows.cloud_storage)
            .filter(|storage| storage.enabled)
            .map(|storage| {
                if storage.locations.is_empty() {
                    vec![Location::galaxy_default(&meta.client_id)]
                } else {
                    storage.locations
                }
            })
            .unwrap_or_default();

        let client = Self {
            id: meta.client_id,
            secret: meta.client_secret,
            locations,
        };
        let path = state_dir(app_id).join(CLIENT_FILE);
        fs_util::create_parent(&path)?;
        fs_util::write_atomic(&path, serde_json::to_vec(&client)?)?;
        Ok(client)
    }
}

struct Session {
    storage: Url,
    token: String,
}

impl Session {
    fn open(client: &Client) -> Result<Self> {
        let output = gogdl_command()?
            .args(["auth", "--client-id", &client.id])
            .args(["--client-secret", &client.secret])
            .output()?;
        let credentials = serde_json::from_slice(&output.stdout)
            .ok()
            .and_then(|raw| parse_credentials(&raw))
            .context("gogdl gave no login for this game")?;
        let user_id = credentials.user_id.context("the GOG user id is missing")?;
        Ok(Self {
            storage: Url::parse(&format!("{CLOUD_STORAGE}/v1/{user_id}/{}", client.id))?,
            token: credentials.access_token,
        })
    }

    fn get(&self, url: Url) -> Result<Response> {
        Ok(http::blocking_client()
            .get(url)
            .header("Accept", "application/json")
            .bearer_auth(&self.token)
            .send()?)
    }

    fn files(&self, folder: &str) -> Result<Vec<CloudFile>> {
        let response = self.get(self.storage.clone())?;
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(Vec::new());
        }
        let mut files: Vec<CloudFile> = response.check()?.json()?;
        files.retain(|file| file.hash != DELETED_FILE_HASH && file.path_in(folder).is_some());
        Ok(files)
    }

    fn fetch(&self, file: &CloudFile) -> Result<(Vec<u8>, Option<SystemTime>)> {
        let mut url = self.storage.clone();
        url.path_segments_mut()
            .map_err(|()| anyhow!("bad cloud storage url"))?
            .extend(file.name.split('/'));
        let response = self.get(url)?.check()?;
        let modified = response
            .headers()
            .get("X-Object-Meta-LocalLastModified")
            .and_then(|date| DateTime::parse_from_rfc3339(date.to_str().ok()?).ok())
            .map(SystemTime::from);
        Ok((response.bytes()?.into(), modified))
    }
}

impl CloudFile {
    fn path_in(&self, folder: &str) -> Option<&str> {
        self.name.strip_prefix(folder)?.strip_prefix('/')
    }

    fn date(&self) -> Result<i64> {
        DateTime::parse_from_rfc3339(&self.last_modified)
            .map(|date| date.timestamp())
            .with_context(|| format!("reading the cloud date `{}`", self.last_modified))
    }
}

impl Location {
    fn galaxy_default(client_id: &str) -> Self {
        Self {
            name: "__default".to_string(),
            location: format!(
                "<?APPLICATION_DATA_LOCAL?>/GOG.com/Galaxy/Applications/{client_id}/Storage/Shared/Files"
            ),
        }
    }

    fn resolve(&self, game: &Game) -> Result<PathBuf> {
        let (variable, rest) = self
            .location
            .strip_prefix("<?")
            .and_then(|location| location.split_once("?>"))
            .filter(|(_, rest)| !fs_util::sanitize_rel(rest).as_os_str().is_empty())
            .with_context(|| format!("unknown save folder `{}`", self.location))?;
        let in_user_folder = match variable {
            "INSTALL" => {
                let installed = find_installed_info(game.effective_app_id())
                    .context("the game is not installed")?;
                return Ok(fs_util::resolve_windows_path(&installed.install_path, rest));
            }
            "SAVED_GAMES" => "Saved Games",
            "DOCUMENTS" => "Documents",
            "APPLICATION_DATA_LOCAL" => "AppData/Local",
            "APPLICATION_DATA_LOCAL_LOW" => "AppData/LocalLow",
            "APPLICATION_DATA_ROAMING" => "AppData/Roaming",
            _ => anyhow::bail!("unknown save folder `{}`", self.location),
        };
        let user = user_folder(&resolve_prefix(game)).context("the prefix has no user folder")?;
        Ok(fs_util::resolve_windows_path(
            &user,
            &format!("{in_user_folder}/{rest}"),
        ))
    }
}

pub fn discover(game: &Game) -> Result<Vec<PathBuf>> {
    Client::fetch(game.effective_app_id())?
        .locations
        .iter()
        .map(|location| location.resolve(game))
        .collect()
}

pub struct GogCloud<'a> {
    game: &'a Game,
    session: OnceCell<Session>,
}

impl<'a> GogCloud<'a> {
    pub fn new(game: &'a Game) -> Self {
        Self {
            game,
            session: OnceCell::new(),
        }
    }

    fn app_id(&self) -> &'a str {
        self.game.effective_app_id()
    }

    fn session(&self) -> Result<&Session> {
        if let Some(session) = self.session.get() {
            return Ok(session);
        }
        let session = Session::open(&Client::load(self.app_id())?)?;
        Ok(self.session.get_or_init(|| session))
    }
}

impl SaveCloud for GogCloud<'_> {
    fn folders(&self) -> Result<Vec<SaveFolder>> {
        Client::load(self.app_id())?
            .locations
            .iter()
            .map(|location| {
                let path = location.resolve(self.game)?;
                Ok(SaveFolder::new(self.app_id(), &location.name, path))
            })
            .collect()
    }

    fn newest(&self, folder: &SaveFolder) -> Result<Option<i64>> {
        let mut newest = None;
        for file in self.session()?.files(&folder.name)? {
            newest = newest.max(Some(file.date()?));
        }
        Ok(newest)
    }

    fn download(&self, folder: &SaveFolder, _cloud: i64) -> Result<()> {
        let session = self.session()?;
        let mut fetched = Vec::new();
        for file in session.files(&folder.name)? {
            let path = file.path_in(&folder.name).map(fs_util::sanitize_rel);
            let path = path.context("a cloud file has no path")?;
            fetched.push((folder.path.join(path), session.fetch(&file)?));
        }

        folder.clear()?;
        for (path, (contents, modified)) in fetched {
            fs_util::create_parent(&path)?;
            let mut file = fs_err::File::create(&path)?;
            file.write_all(&contents)?;
            if let Some(modified) = modified {
                file.set_modified(modified)?;
            }
        }
        Ok(())
    }

    fn upload(&self, folder: &SaveFolder) -> Result<i64> {
        let output = gogdl_command()?
            .arg("save-sync")
            .arg(&folder.path)
            .args([self.app_id(), "--os", "windows", "--ts", "0"])
            .args(["--name", &folder.name, "--force-upload"])
            .output()?;
        let log = String::from_utf8_lossy(&output.stderr);
        if !output.status.success() || log.contains("error uploading a file") {
            anyhow::bail!("gogdl save-sync failed: {}", log.trim());
        }
        self.newest(folder)?
            .context("the cloud is still empty after uploading")
    }
}

fn get_json<T: DeserializeOwned>(url: &str) -> Result<T> {
    Ok(http::blocking_client().get(url).send()?.check()?.json()?)
}
