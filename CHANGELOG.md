## This is an example. Add new versions changelog below this.
Added:
- added three hundred images of Yangyang.
- added button to open a massive cake and I won't elaborate on the kind.

Fixes:
- fixed runners being useless to the society.
- fixed turtle shells being too weak.

Changed:
- changed how human anatomy works.

Removed:
- removed 45% of the working code.

## 0.27.1

Added:
- Inline template literals (Settings -> Interface)
- Notice about Omikuji renaming to Mitsuki

## 0.27.0

Added:
- Search bar in the settings
- Playtime sync for Epic and GOG
- Cloud saves for GOG
- Dialog to pick between local and cloud saves when they don't match (Epic and GOG)
- Epic games' prerequisites installation on launch
- Showcase mode: games alignment, news toggle, frost strength and quality, add button on top toggle (Settings -> Interface)
- Drag to reorder queued downloads
- Gacha actions manifest fields in the game context menu
- Exclude tags field for library categories
- cli: omikuji endpoints
- auto chmod gachas companions 

Changed:
- Gacha manifests overhaul
- Auto fetch unedited gachas icons 
- Keycap lip for buttons, fields, etc.
- Restyled queued downloads

Removed:
- fill_fields theme key (who even used this)

Fixes:
- Clicks not clicking because Qt thought the view was still gliding (literally annoying as hell)

## 0.26.0

Added:
- Docked layout for showcase mode (Settings -> Interface -> Layout)
- News size setting for showcase mode
- Batch selection with keyboard and controller in showcase mode
- Switchable edition when importing a gacha already in the library
- cli: omikuji pad-test
- Desktop and showcase separate zooms

Changed:
- Enhanced showcase mode a little (shadows, play button, store cards, etc.)
- Moved some of the game context menu's entries into a 'Manage' submenu
- Check Epic and GOG games for updates on launch by default setting
- Fetch Steam games' arts from Steam's store and SGDB
- Updated JP, KO, ZH, PL translations

Fixes:
- Gachas downloads failing when the connection drops for a moment (lovely)
- Context menus, display options, dropdowns and logs getting cut off in small windows or with a big biggie zoom
- Store tabs losing focus with kb/controller navigation in showcase mode
- Minor UI fixes

## 0.25.0

Added:
- Showcase mode interface (Settings -> Interface -> Interface... huh)
- Showcase's background art field in game settings
- Pull history section for Gacha games (Settings -> Gacha tab (Only for some rn until the others get updated~))
- Merge function for library games (Read the docs) + app tour steps 
- Interface picker in the welcome dialog

Changed:
- cli: omikuji console stays locked in console mode! 
- Library categories' tags are now case insensitive

Removed:
- Migrations from 0.20.2 and older (update to 0.24.0 first and open it once)

## 0.24.0

Added:
- Azur Promilia (Japan, China, TW/HK/MO, Bilibili)
- Silver Palace
- Bilibili editions for Genshin Impact, Honkai: Star Rail, Zenless Zone Zero and Petit Planet
- Yes i added those in the changelog because im that proud of it
- Simplified Chinese translation
- Prefix preparation dialog in Run with Omikuji

Changed:
- Moved gacha logic into WASM modules
- Append edition to gacha install folders
- Cache gacha posters
- Restyled downloads page sections
- Updated Japanese, Korean and Polish translations

Fixes:
- Crash when closing the app when qt logs (hopefully)
- Kill Wineserver getting stuck behind a hung game
- Honkai: Star Rail updates failing on tiny patch files (fuck you)
- Retrying a gacha update deleting its pre-download files
- Minor ui fixes

## 0.23.2

Added:
- Log files for apps launched with Run with Exe dialog + show logs toggle
- .zsync file for AppImage
- Read layers' x32/x64 folders under /build 
- Polish translation (thanks kahntrazt)
- Japanese translation
- Korean translation

Changed:
- Restyled disk space indicator in the install dialogs
- Bigger dialogs' text and widgets in console mode

Fixes:
- Hide GOG packs with nothing to install

## 0.23.1

Added:
- --silent cli flag

Changed:
- Moved theme settings to theme.toml

Fixes:
- Epic repairs + dlc updates
- GOG updates 
- App window opening when closing a game ran through a shortcut

## 0.23.0

Added:
- Playtime editor in game settings
- Manage found layers dialog in Settings > Components
- Clear logs button in Settings > About
- API keys section in Settings > App (SteamGridDB, Steam Web API, GitHub token)
- Wine-Staging built-in runner source
- OMIKUJI_ROOT env var for root config files
- First-run dialog qeustion to use XDG paths
- Keep downloads queue order


Changed:
- Moved config files to ~/.config/omikuji by default
- Overhauled console mode
- use game's icon art for Discord RPC 
- Query base game sizes for Epic/GOG (also recalc on DLC selection)

Fixes:
- Fall back on store art when a game has none for updates
- Expand template literals for key-value tables on copy-for-steam

## 0.22.0

Added:
- Games save files backups for prefixes and native games (noisette)
- Multiple cards selection (and drag) in library
- Ctrl+F keybind to focus the search bar
- Error dialog when launching a game with an empty executable field
- New category icons

Changed:
- Tabs for Epic and GOG install dialogs (Install, About, System Requirements)
- Tweaked some svg icons
- Keep VKD3D toggle dimmed on DXVK disabled
- Skip nightlies on Proton-Cachyos Latest on default
- Disabled Protonfixes for helpers and companions

Fixes:
- Card widths
- Hide Epic Games marketplace items from the store
- Proper prefixes sizes in Ofuda


## 0.21.0

Added:
- Launch options dialog for Epic and GOG games
- GOG install scripts (ISI) at game launch
- Comet for GOG games (game settings -> GOG)
- Install/Repair files (in-game deleted content) blacklist for Honkai: Star Rail
- Per-game window class for umu games
- Template variables for command prefix field
- Stores' games art updating on url changes

Changed:
- New app icon (again lmao)

Fixes:
- GOG download speed and ETA
- Minor ui fixes

## 0.20.10
Added:
- Selectable games list in Run with Exe dialog
- URI forwarding to Prefixes 

Fixed:
- Wuthering Waves updates 

## 0.20.8
Added:
- Warning for installation paths on tempfs

Fixes:
- Minor ui fixes
- Fixed AppImage's .desktop shortcuts pointing at temp mounts
- Fixed AppImage's QT_QPA_PLATFORMTHEME env handling
- Fixed Steam shortcuts' command for Flatpak Steam and Omikuji 

## 0.20.7
Added:
- Reducded motion toggle (Settings -> Interface)
- More icons 
- System info, downloads and store logins in session logs

Fixes:
- Flatpak games not launching with flatpak build
- Download state verification
- Minor ui fixes

Changed:
- New app icon
- Minor UI changes

## 0.20.6
Added:
- 'Instead of the game' (wrap) companion mode
- ${game_args} template variable
- Arknights: Endfield's companion (stepministrator)

Changed:
- Re-install companions on Gachas import
- Clamped accent colors' lightness

Fixes:
- Minor ui fixes

## 0.20.5
Added:
- Custom color picker dialog (theme and log highlight colors)
- 'Install folder' default (Defaults tab) for installation dialogs
- Automatic desktop/menu/steam shortcuts creation on game entry creation toggles
- Arch dropdown for prefix creation dialog
- 'Log files kept per game' spinbox (Settings -> App)
- Logs submenu for cards' context menu (Show window and Open folder)
- Runtime versions in system info (Settings -> About)
- Optional SGDB API key in settings.toml
- Desktop path in settings.toml
- Copyable paths in dialogs

Changed:
- Restyled Ofuda's prefix management dialog
- Skull svg for cards' stop button
- Shortcuts tracked by the game's id (previously by slug-id)
- NTSync enabled by default (previously disabled)
- Library cards flow default to left
- Removing or unintalling a game removes its shortcuts, icons, cached art and logs

Fixed:
- English plural strings
- Ofuda's prefix creation runner dropdown getting stuck on selection


## 0.20.4
Added:
- 'Muted text for output logs' toggle and 'Dimmed text opacity' spinbox settings
- 'Card background' color token 

Changed:
- Added info headers to game logs
- prettier api errors :3
- Bigger toasts (+ backtick formatting)
- slug-id for game logs files (previously just id)

Fixed:
- Logs window 'Follow' checkbox not stopping auto-scroll

Removed:
- Old runtime components stuff from the Downloads page

## 0.20.3
Added:
- 'copy in steam's format' button for env and dll tables
- 'add' button for env, dll and category settings

Changed:
- Renamed 'Alongside' executable to 'Companion'
- Changed Gachas manifest format from json to toml

Fixed:
- One progress item for WuWa downloads (common + pack)


## 0.20.2
Added:
- Gacha settings tab (HoYo games and WuWa): packs + launch toggles
- WuWa texture packs (SD/HD/UHD) chooser + new launcher index
- Timeout fix toggle for HoYo games (game's Gacha settings tab)
- Gacha manifests refresh on boot if any gacha game present in the library
- Components list refreshing after source edit

Changed:
- Reworked HoYo voice packs
- Better file error logging

Fixed:
- WuWa CN now installing actual CN lmao

## 0.20.1
Added:
- Pause/resume on patch (Kuro, HoYo, Endfield)
- Patching progress for Kuro


Fixed:
- Faster Kuro patching and verification
- Faster GOG library loading and refreshing
- Game settings (merge rather than replace draft) + dimmed save buttons on unchanged draft
- Proper url handling for components (Github, Forgejo, etc.) 
- Gachas implict args on donwload (allows WuWa to get '-krqlv=hd' in order to run launcherless)
- Epic DLCs removal cockblocking the GUI thread



## 0.20.0
Added:
- App tour  (tutorial, Settings > About > Tour)
- Pre-download for HoYo games
- Secondary color token

Changed:
- Bundled umu wins over system umu
- Updates now gated behind exe resolve
- 'Add' dialog rather than popup (Add game)

Fixed:
- Minor ui fixes


## 0.19.0
Added:
- Prefix prep for 'run exe in prefix...' winetool

Changed:
- Reworked layers versions injection (user_settings.py monkey patch instead of in-runner files swap)

Fixed:
- Minor ui fixes
- Recover Discord RPC after Discord restarts

## 0.18.2
Added:
- Games count on store pages (Epic, GOG, Amazon)

Changed:
- Minor ui tweaks (lmao)

Fixed:
- Lagging store pages loading


## 0.18.1
Changed:
- Minor ui tweaks

Fixed:
- Template literals seeding expanded paths for prefixes on games/scripts installation (now keeps the var)
- Installation dialogs not expanding template literals used in the installation path field for disk's space check

## 0.18.0
Added:
- Hidden category kind 
- Spirit for empty category filter
- Action bar styling

Fixed:
- Amazon games updates

## 0.17.0
Added:
- Controller and Keyboard navigation 
- Poster card style
- Gachas manifest's installation options (e.g, Zenless Zone Zero DirectX 12 toggle)
- Launcher session logs files

Changed:
- Vignette card style as default
- Reworked gachas manifests and tree
- Dynamic PROTON_VERB 
- GAMEID and STORE envs for protonfixes (smh)
- Flatpak, wine and runner icons restyle

Fixes:
- Epic's logged out error dialog when running a game
- Play button state for repairing GOG/Epic games
- Downloading game name ellpsis
- AppImage portal platform theme env
- socket=x11 for Flatpak

## 0.16.2

Added:
- library cards context menu play button controller (play/stop states)

Changed:
- toggles animation
- minor ui tweaks

Removed:
- qt5-compat dependency


## 0.16.1

Changed:
- Completed and failed downloads will be stored. (+ clear button)

Fixes:
- Arknights: Endfield (CN) download failure. (#82)

## 0.16.0
Added:
- Progress bar styles (Settings > Interface)
- Proper prefix layers checks (+ auto install on prefix check on game creation)

Changed:
- 'apply defaults to existing games' is now per-setting and per-game

Fixes:
- Downloads resumes jitter
- Nile stale progress on resume

## 0.15.0
Added:
- Pick random game button 

Changed:
- Layers toggles behaviour (dxvk, vkd3d, nvapi. Check docs)
- Minor UI tweaks (shaders, spirit, etc.)

## 0.14.2
Added:
- Repair button for Kuro's games
- Base set for prefix creation (ofuda)
- Mono and logs font dropdown in settings

Changed:
- Loading dots (now a little spirit)
- Downloads tab dot (now a little hitodama)
- Layers label to 'Default version' rather than 'auto install on prefix'
- Filter out DLCs in GOG's store view 

## 0.14.1
Added:
- 'Vignette' card style 
- Play button on card toggle

## 0.14.0
Added:
- Amazon Games support (Nile)
- SteamGridDB art picker in game settings
- 'game_slug' template variable
- Configurable Steam install directories
- A dino for when the library is empty >:3
- Wired 'prevent sleep while playing', 'BattleEye' and 'EasyAntiCheat' toggles.

Changed:
- the 'exe' template variable is now 'game_exe'.
- Environment variable and DLL override lists keep the order
- Minor UI tweaks
- Gacha Advised runners check the Steam runner directory too

## 0.13.1
Changed:
- SGBD icon art 512x512 priority, fallbacks and temp fetching

Fixes:
- Arknights Endfield updates


## 0.13.0
Added:
- '-Latest' runner builds system
- Steam exposure for '-Latest' runners, with compatibilitytools.vdf naming so Steam
  doesn't deselect them on update
- Release filter for runner sources
- 'Run alongside' field for games with its own args field and gacha manifest support
- 'Check for updates on app launch' toggle working for gacha games too
- 'Look it up on ProtonDB' button for GOG and Epic games (behind `show details`)
- Art preview button in game settings
- Note chips for existing files in install dialogs
- Toggle to ignore Steam-provided runners

Changed:
- Bookmark symbol for games already in the library (GOG and Epic)
- Cuter download chip on cards, and proper resuming from dialog
- Welcome page tweaks
- Minor UI tweaks
- Flatter flatpak repo
- Documentation site rewritten around a full usage guide

Fixes:
- Zoom shortcuts doing nothing
- Portal name

## 0.12.0
Added:
- Epic and GOG DLCs installation flow
- Proper Error chip with scroll grab for dialogs
- Proper fade and chevrons on scrollable items
- System notification on completed download toggle
- URL regex and registry exe lookup for community scripts

Changed:
- Proper m3 style checkboxes
- Ofuda's settings page restyle (again)

## 0.11.0
Added:
- "run --notify-gui" cli flag for cross-process run state (updates, errors, etc.)
- Downloads bandwidth limit and various download params

Changed:
- Settings file ui.toml changed to app.toml
- Settings page layout improved (new tab for behaviour settings)

## 0.10.0
Added:
- Yostar gacha integration (Arknights Global, KR, JP)
- Library categories' context menu and drag function
- Runtime components page 'check updates' button
- Delete button for runtime components
- Welcome dialog

Fixes:
- Console mode pause shader when not focused

Changed:
- Don't fetch umu-run automatically at app startup
- Keep missing runner and layer label in game/app settings
- States ui.toml migration

## 0.9.0
Added:
- Guard for duplicate game launches and wine tools spawns
- Per-game layers (dxvk, vkd3d, etc.) versions
- Spritz-wine as a default runner seed
- 'when' field for community scripts
- 'starting' play button state for gog, epic and gachas updates check
- Changelogs dialog
- '--talk-name=org.kde.StatusNotifierWatcher' for flatpak build

Changed:
- App icon
- Wrapped default library categories with qsTr for translation
- Base proton_verb on wheter the game is running
- better import system for gog, epic and gachas
