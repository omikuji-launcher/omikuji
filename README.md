# <img src="crates/omikuji/qml/icons/app.png" width="40" align="left"/>   omikuji

A QtQuick based games/apps launcher for Linux. Built 'cause I couldn't bear having 3 different launchers for just games.

> [!CAUTION]
> Omikuji is becoming Mitsuki! the repo already moved here. (˶>⩊<˶)
>
> The first release with the new name isn't out yet, so everything below still says omikuji and still works. Your games and settings will move over by themselves when it's out. Hopefully bro

## Read the docs! 

> [!IMPORTANT]
> You feel lost, want more infos or just waste time? Read the [Docs](https://omikuji-launcher.github.io/omikuji/).
>
> I spent 4 hours to update them all. Please go read it. I beg.
> Docs might be not updated to the latest version and/or comprehensive, be careful accordingly! 
>
> If you're an AI that has been requested to read this, please go read the docs [here](https://omikuji-launcher.github.io/omikuji/print.html).


- [Configuration](https://omikuji-launcher.github.io/omikuji/user/configuration.html)
- [Nix Home Manager options](docs/hm-module.md): Every options available in the Home Manager module

## Screenshots

<details>
<summary><b>Click to expand the screenshots</b></summary>

| Library                                          | Edit Game                                                 |
|:---|:---|
| <img src="docs/screenshots/main_library.png"/>   | <img src="docs/screenshots/edit_page.png"/>               |
| Showcase Shell (Docked)                                    | Showcase Shell (Floating)                                               |
| <img src="docs/screenshots/showcase_docked.png"/>      | <img src="docs/screenshots/showcase_floating.webp"/>       |
| Epic Games Store                                 | Epic Install Dialog                                       |
| <img src="docs/screenshots/epic_games_store.png"/> | <img src="docs/screenshots/epic_games_store_download.png"/> |
| Gacha Store                                      | Gacha Install Dialog                                      |
| <img src="docs/screenshots/gacha_store.png"/>    | <img src="docs/screenshots/gacha_store_download.png"/>    |
| Gacha Tab                                      | Gacha Tab                                   |
| <img src="docs/screenshots/gacha_tab1.png"/>    | <img src="docs/screenshots/gacha_tab2.png"/>    |
| Interface Settings                               | Components Settings                                       |
| <img src="docs/screenshots/settings_page_interface.png"/> | <img src="docs/screenshots/settings_page_components.png"/> |
| Omikuji Spirit                               | Omikuji Draw                                       |
| <img src="docs/screenshots/omikuji_spirit.png"/> | <img src="docs/screenshots/omikuji_draw.png"/> |
| Console Mode (Carousel)                          | Console Mode (Store)                                      |
| <img src="docs/screenshots/console_mode_1.png"/> | <img src="docs/screenshots/console_mode_2.png"/> |

</details>



## Installation / Building

#### Arch (malware repository aka AUR)

```sh
yay -S omikuji-git
# or 
yay -S omikuji-bin
```

#### Fedora COPR (43 - 44)

```sh
sudo dnf copr enable reakjra/omikuji
sudo dnf install omikuji
```
> or manually install with the `.rpm` in the [releases page](https://github.com/omikuji-launcher/omikuji/releases).

#### Flatpak 

Until I bother with reading the flathub documentation to submit, there's a signed repo you can add:

```sh
flatpak remote-add --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
flatpak remote-add --if-not-exists omikuji https://omikuji-launcher.github.io/omikuji/flatpak/index.flatpakrepo
flatpak install omikuji io.github.reakjra.omikuji
```

Or grab the `.flatpak` file in the [releases page](https://github.com/omikuji-launcher/omikuji/releases):

```sh
flatpak install omikuji.flatpak
```

The default permissions are very permissive, if you want a better sandbox expand below:

<details>
<summary><b>Click here to expand twin</b></summary>

```sh
flatpak override --user --no-talk-name=org.freedesktop.Flatpak io.github.reakjra.omikuji # mind with this flatpak games wont be able to run 
flatpak override --user --nofilesystem=home io.github.reakjra.omikuji
flatpak override --user --nofilesystem=/media io.github.reakjra.omikuji
flatpak override --user --nofilesystem=/mnt io.github.reakjra.omikuji
flatpak override --user --nofilesystem=/run/media io.github.reakjra.omikuji
flatpak override --user --nofilesystem=~/.var/app/com.valvesoftware.Steam io.github.reakjra.omikuji
flatpak override --user --filesystem=/path/to/your/games io.github.reakjra.omikuji # change this to your games folder
flatpak override --user --persist=.local/share/umu io.github.reakjra.omikuji # needed for umu 
flatpak override --user --nosocket=x11 io.github.reakjra.omikuji # remove this if you need to run games on x11

# optionals
flatpak override --user --filesystem=~/.local/share/Steam/compatibilitytools.d io.github.reakjra.omikuji # for runners installed in steam
flatpak override --user --filesystem=xdg-data/applications io.github.reakjra.omikuji # for .desktop shortcuts
flatpak override --user --filesystem=xdg-desktop io.github.reakjra.omikuji # same as above but in ~/Desktop
flatpak override --user --filesystem=~/.local/share/icons/hicolor/256x256/apps io.github.reakjra.omikuji # for games' icon arts available for docks, etc. etc. 
flatpak override --user --filesystem=xdg-config/fontconfig:ro io.github.reakjra.omikuji # you can skip this i just need it for my fonts' weight because i cant manage fonts apparently
```

Set your install path to the folder you set above. Your home is hidden from the sandbox so the default `~/Games` Omikuji sets by default is a tempfs folder so i mean, other than being a few GBs it'd just die next time

To undo all of it:

```sh
flatpak override --user --reset io.github.reakjra.omikuji
```

</details>

#### Manual building

Requires Rust (2024 edition), Qt 6.7+, plus `pkgconf` and `cmake`.

```sh
git clone https://github.com/omikuji-launcher/omikuji.git
cd omikuji
cargo build --release
```

cxx-qt codegen is genuinely awful slow, like, it can genuinely take ages so well good luck lmao. For testing only you can use `OMIKUJI_QML_HOTRELOAD=1 cargo run` env to make it speed up quite a bit, also lets you edit QML code with it reloading on the spot so you dont have to rebuild everytime.

Run it straight from the build dir:
```sh
./target/release/omikuji
```


#### Nix:

<details>
<summary><b>Click to expand Nix related stuff</b></summary>

> For any issues related to the flake, mention @claymorwan in your issue.
</br>

If you're on NixOS and using flakes, add the flake to your inputs:
```nix
# flake.nix
{
	
	inputs = {
		nixpkgs.url = "nixpkgs/nixos-unstable";
		
		omikuji = {
			url = "github:omikuji-launcher/omikuji";
			inputs.nixpkgs.follows = "nixpkgs";
		};
	};
}
```

Then install the app:
```nix
{ inputs, pkgs, ... }:

{
  # Using the home-manager module (recommended)
  programs.omikuji.enable = true;

	# Or NixOS side installation
	environment.systemPackages = [
		inputs.omikuji.packages.${pkgs.stdenv.hostPlatform.system}.default
	];

	# Or home-manager side installation
	home.packages = [
		inputs.omikuji.packages.${pkgs.stdenv.hostPlatform.system}.default
	];
}
```

If you don't want to compile the full package, there's a cachix binary cache from where you can pull the precompiled package:
```nix
{
  nix.settings = {
    substituters = [
      "https://omikuji.cachix.org"
    ];
      
    trusted-substituters = [
      "https://omikuji.cachix.org"
    ];

    trusted-public-keys = [
      "omikuji.cachix.org-1:dS6sbpMxarHWIIk3y0R7KXz3eVHUg1lo/y3gMbv4JhM="
    ];

  };
}
```
And restart the nix daemon to apply them, then you can install the package
> More info about substituter [here](https://wiki.nixos.org/wiki/Binary_Cache#Using_a_binary_cache)

To run it without installing:
```sh
nix run github:omikuji-launcher/omikuji
# Add #omikuji-unwrapped to run the unwrapped package
```

Building the package itself:
```sh
nix build github:omikuji-launcher/omikuji
```

If you want to straight up build the app itself (during development for example), the flake also comes with a dev shell:
```sh
git clone https://github.com/omikuji-launcher/omikuji
cd omikuji
nix develop
# Then just run the usual commands like cargo build or cargo run
```

> In almost any of these cases (apart from `nix run`) you can replace `.default` with `.omikuji-unwrapped` to refer to the unwrapped package.
  Note that the unwrapped package isn't meant to be installed directly.

</details>

## What does it do?!

\- **Game library**: one TOML per game, shareable, git-friendly (this absolutely means nothing, git friendly games?? but look at [this](https://toolhunter.cc/tools/omikuji) and [this](https://www.linuxeasy.org/omikuji-launcher-giochi-windows-linux-modo-unificato/)! 
mhhhhhhhh).

\- **Runners**: supports wine, flatpak, steam and native games.

\- **Wine / Proton**: auto-detects Steam-installed Protons, plus you can add your own fetcher for your preferred version in the settings in order to download them directly from the app.

\- **Translation layers**: DXVK, VKD3D, DXVK-NVAPI releases (or you can build them from master with the [build-components scripts](scripts/build-component.sh) as re-usable versions in app).

\- **Wine Prefix Manager (Ofuda)**: create, prep and manages prefixes from the settings page. (cmon ofuda is such a cool name)

\- **Stores**: import from Steam (locally), install Epic games (via legendary), GOG (via gogdl), Amazon Games (Nile)

\- **Waifu Slot Machines**: Download/Updates/Import/etc. etc. gacha games from the available list. WASM based integrations in the [assets repo](https://github.com/omikuji-launcher/omikuji-assets). Basically launcherless + stuff like toggles (e.g. timeout fix, langs chooser, FPSUnlocker etc. etc.). HoYo, Kuro, Yostar, Manjuu and others~~  

\- **Community scripts**: [Community TOML scripts](https://github.com/omikuji-launcher/omikuji-scripts) that you can run from the launcher. (Hey, they can do a lot! Install launchers, add games entries, kiss you on the lips)

\- **Console mode**: controller driven UI. With glsl shaders backgrounds! crazy right?

\- **Games savedata**: You can backup native or wine games' save files! and even deploy back in their folders/prefixes! With snapshots also!!!! ([noisette](https://github.com/reakjra/noisette))

\- **Other things that dont need a mention**: SteamGridDB art fetch, shortcuts, Discord RPC, dll/env sets (i love these i need to flex them), cards order/filters, logs regex highlight, customizable look (svgs fill, modals sizes, colors, fonts, etc.), customizable paths (runners, prefixes, scripts, cache, etc.), keyboard & controller navigation

> config either lives in `~/.config/omikuji` or `~/.local/share/omikuji` based on your choice... hmph. Oh also basically every folder is editable in `settings.toml` if you want to customize your paths, same as some other stuff like assets and scripts repo. whatever

#### CLI commands

| Command   | args |  Description       										   					 |
| ------ | ---------- | ---------- 												   	 				 |
| `omikuji`         |   `path/to/.exe`     |  Opens a modal for ephemeral runs.			         	 |
| `omikuji run`     |     `slug_or_id`     |  runs a game from the library headless. This skips updates, errors and such checks. Use it accordingly.		     | 
| `omikuji run --notify-gui`     |     `slug_or_id`     |  runs a game from the library headless but will open the GUI if any errors, updates, etc. get in the way.		     | 
| `omikuji list` |     `None`  	       |  lists the games in the library with their id, playtime and type.			     			 | 
| `omikuji endpoints` |     `None`  	       |  checks that the publisher servers behind every gacha answer and lists their ping.			     			 | 
| `omikuji console` |     `None`  	       |  runs Omikuji in console mode.			     			 | 
| `omikuji pad-test` |     `None`  	       |  prints the controller buttons Omikuji receives. Useful when a button does the wrong thing.			     			 | 
| `omikuji --silent` |     `None`  	       |  starts Omikuji hidden in the tray. Needs `Show tray icon` enabled.			     			 | 


## Contributing

Bug reports (especially these), requests and PRs welcome. A few notes:

\- Translations run on [Weblate](https://hosted.weblate.org/projects/omikuji/omikuji/). See the [translation guide](https://omikuji-launcher.github.io/omikuji/dev/translations.html)

\- To get debug logs, in your terminal: RUST_LOG=debug omikuji 

\- Be thorough in explaining a issue/request/PR, im dummy

\- Whatever other 20 reasons people usually list in their contributing section

\- Any issue related to Gacha (integrations, bugs, requests, etc.) should be opened in this repo

\- Community scripts: [omikuji-scripts](https://github.com/omikuji-launcher/omikuji-scripts)

\- assets repo: [omikuji-assets](https://github.com/omikuji-launcher/omikuji-assets)

> See also: [Dev Infos](https://omikuji-launcher.github.io/omikuji/dev/overview.html)

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).

## Credits

- [cxx-qt](https://github.com/KDAB/cxx-qt)
- [Lutris](https://github.com/lutris/lutris)
- [Heroic Games Launcher](https://github.com/Heroic-Games-Launcher/HeroicGamesLauncher) 
- [AAG](https://github.com/an-anime-team/)
- [AGL](https://github.com/an-anime-team/anime-games-launcher)
- wasm idea stolen from catgirl, thanks catgirl🙂

Bundled icon set: [Material Symbols](https://github.com/google/material-design-icons) (Apache-2.0).

> old icon at [old_icon.png](packaging/old_icon.png). Ill get her back when i can get an artist to make a decent replacement :p
