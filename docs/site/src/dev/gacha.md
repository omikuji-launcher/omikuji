# Gacha integrations

Omikuji doesn't know how to install any gacha game. Each publisher's logic lives in a game module: a small Rust crate compiled to WebAssembly that Omikuji downloads together with the manifests and runs in a sandbox.

A module answers questions about a game (how big the install is, whether there's an update, which voice packs exist) and turns a job like "install" or "update to 4.0" into a plan. Omikuji runs the plan: downloads, hash checks, patching, extraction and moving files into place. The module never writes to the disk itself.

A new game from a publisher that already has a module only needs a manifest. A new publisher needs a new module.

The full API lives in the [module reference](../api/omikuji_module/index.html).

## Layout

Modules and manifests live in [omikuji-assets](https://github.com/omikuji-launcher/omikuji-assets):

- `gacha/<game>/manifest.toml` describes a game and names its module.
- `modules/` is a cargo workspace with one crate per module plus `kit`, the helpers they share.

Omikuji fetches every manifest from `[assets] fetch_url` and then `modules/<name>.wasm` for each module a manifest names.

The contract is the `omikuji-module` crate in this repo. It holds the types both sides share and only changes with an Omikuji release (hopefully the least possible lmao).

### The manifest

These are the fields a module cares about:

```toml
module = "mypublisher"
data_folder = "MyGame_Data"

[strategy_config]
api = "https://api.mypublisher.example"
voice_dir = "StreamingAssets/Audio"

[[editions]]
id = "global"
strategy_config = { game_id = "abc123" }

[[editions]]
id = "china"
module = "mypublisher-cn"
strategy_config = { game_id = "xyz789", api = "https://api.mypublisher.example.cn" }
```

`module` applies to every edition unless an edition sets its own. Each edition's `strategy_config` is merged over the top-level one key by key and the module reads the result with `game.config::<T>()`. Api ids, keys and folder names belong there so one module can serve every game of a publisher.

An edition can also set these:

- `icon` is a file next to the manifest, like `icon-china.png`. Library entries of that edition use it instead of `icon.png`.
- `background_edition` is the id of another edition. The showcase shows that edition's background.
- `news_edition` does the same for the news.

## A minimal module

A module is one more crate in the `modules/` workspace, listed in its `members`:

```toml
[package]
name = "mypublisher"
version = "0.1.0"
license = "GPL-3.0-or-later"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
kit.workspace = true
omikuji-module.workspace = true
serde.workspace = true
```

This one installs a game from a made-up api that lists every file of the latest version with its size and md5:

```rust
use kit::version::dotversion;
use omikuji_module::anyhow::Result;
use omikuji_module::http::Request;
use omikuji_module::plan::{File, Hash, Job, Plan, Source};
use omikuji_module::{Game, GameModule, InstallSize, Update, export};
use serde::Deserialize;

struct MyPublisher;

export!(MyPublisher);

#[derive(Deserialize)]
struct Config {
    api: String,
    game_id: String,
}

#[derive(Deserialize)]
struct Release {
    version: String,
    cdn: String,
    files: Vec<ReleaseFile>,
}

#[derive(Deserialize)]
struct ReleaseFile {
    path: String,
    size: u64,
    md5: String,
}

impl Release {
    fn latest(game: &Game) -> Result<Self> {
        let config: Config = game.config()?;
        Request::get(format!("{}/release", config.api))
            .query("game", &config.game_id)
            .send()?
            .check()?
            .json()
    }

    fn size(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }
}

impl GameModule for MyPublisher {
    fn install_size(game: &Game, _packs: &[String]) -> Result<InstallSize> {
        let size = Release::latest(game)?.size();
        Ok(InstallSize {
            download_bytes: size,
            install_bytes: size,
        })
    }

    fn check_for_update(game: &Game, installed: &str) -> Result<Option<Update>> {
        let release = Release::latest(game)?;
        Ok((release.version != installed).then(|| Update {
            download_bytes: release.size(),
            version: release.version,
            can_diff: false,
            delta_supported: false,
            pre_download: false,
        }))
    }

    fn plan(game: &Game, _job: &Job, _round: u32) -> Result<Option<Plan>> {
        let release = Release::latest(game)?;
        let mut plan = Plan {
            version: release.version,
            ..Plan::default()
        };
        let source = plan.source(Source::https(release.cdn));
        for file in &release.files {
            let hash = Hash::md5(&file.md5);
            plan.files
                .push(File::whole(&file.path, file.size, hash, source, &file.path));
        }
        Ok(Some(plan))
    }

    fn installed_version(_game: &Game) -> Result<Option<String>> {
        dotversion()
    }
}
```

`install_size`, `check_for_update` and `installed_version` are the only methods without a default. `plan` has a default too but it refuses every job. Everything else stays at its default: no packs and no import or repair.

The plan lists one `Source` with the cdn as base url and every file name is appended to it. `File::whole` splits files bigger than 16 MiB into ranged chunks that download in parallel. Files already in the game folder at the right size are skipped. Set `verify` on the plan when a file can change without changing size.

## How a job runs

Most questions come from the UI. The install dialog asks `install_size`, `packs` and `pack_sizes`. The update check asks `check_for_update` with the installed version Omikuji has stored. Importing a folder asks `owns_install` for every edition and then `installed_version`. The showcase interface asks `background` and `news` when a game is selected and keeps the answers for half an hour. Refreshing the pull history asks `pulls_history` and adds the new pulls to the ones saved for that account.

Installs, updates, repairs, imports and pack downloads all go through `plan`. Omikuji runs the plan in a fixed order:

1. archives
2. patches
3. builds
4. files
5. moves, then deletes, then writes

Then it stores `plan.version` as the installed version.

### Rounds

Some updates can't be planned in one go, like a bundle that has to be extracted before its contents say what to patch. A plan with `again` set gets applied and then `plan` is asked again with `round` one higher. The next plan can read what the last one left in the game folder. A job that still wants more after 8 rounds fails.

### Unpack and build

Two hooks let a module do the work itself when the files can't just be downloaded.

A source with `Unpack::Module` sends every chunk it downloads to `unpack` and the module returns the real bytes. It's meant for custom compression or encryption. The result has to be exactly the chunk's `size`.

A `Build` makes files out of other files, like a publisher's own diff format. Omikuji downloads its `fetch` files, opens them together with its `originals` from the game folder and calls `build` with the build's id. The module reads inputs through `Files` and writes every output in full. `Input::zstd` decompresses on the host where it runs a lot faster than in wasm. Omikuji checks each output's hash afterwards. If a build fails, its outputs get downloaded through their own chunks instead.

### Pre-downloads

An update with `pre_download` on only downloads. Patches, files, build inputs and archive parts go into an update folder next to the game. The real update picks them up from there once the version is out. The module plans both the same way: only the `pre_download` flag in the `Job::Update` differs.

## Testing locally

Modules build for `wasm32-unknown-unknown` and need the target installed:

```sh
rustup target add wasm32-unknown-unknown
```

`scripts/serve-assets.sh` in omikuji-assets builds every module and serves the repo on `127.0.0.1:8377`. It works with any installed Omikuji. It also builds the `shmwrap` tool, which needs `mingw-w64` and the `x86_64-pc-windows-gnu` target.

Modules build against the contract pinned in `modules/Cargo.toml`. To use a local one pass the path of the omikuji repo:

```sh
scripts/serve-assets.sh ../omikuji
```

While it runs `fetch_url` under `[assets]` in `settings.toml` points at the local copy. Stopping it with Ctrl+C puts the old value back. Restart Omikuji after both.

The script copies everything when it starts. After changing a manifest restart the script and then Omikuji.

Module code has a faster loop. Omikuji loads `modules/<name>.wasm` from its gachas folder (`~/.local/share/omikuji/gachas` by default) and reloads it whenever the file changes. Copying a new build there is enough for the next question to use it:

```sh
cd modules
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/mypublisher.wasm ~/.local/share/omikuji/gachas/modules/
```

## Limits

- 256 MB of memory.
- 30 seconds of work between two host calls. Every fetch, read or write starts the count again.
- `https` only for requests and plan sources. A request times out after 60 seconds and a response over 64 MiB fails.
- The game folder is read-only and nothing outside it can be read. A single read is capped at 64 MiB.
- A build can't write more than its outputs' planned sizes.
- A module built against a different `API_VERSION` is refused.
- There is no fallback. Every question to a missing or broken module fails with an error.
