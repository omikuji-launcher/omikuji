# NixOS Module Options


<a id="options-programs-mitsuki-enable"></a>
## [`options.programs.mitsuki.enable`](module.nix#L36)

Whether to enable mitsuki.

**Type:** `boolean`

**Default:** `false`

**Example:** `true`

<a id="options-programs-mitsuki-package"></a>
## [`options.programs.mitsuki.package`](module.nix#L37)

The mitsuki package to use.

**Type:** `package`

**Default:** `pkgs.mitsuki`

<a id="options-programs-mitsuki-extraPackages"></a>
## [`options.programs.mitsuki.extraPackages`](module.nix#L39)


List of packages to pass as extraPkgs to lutris.
Please note runners are not detected properly this way, use a proper option for those.


**Type:** `list of package`

**Default:** `[ ]`

**Example:** `"with pkgs; [mangohud winetricks gamescope gamemode umu-launcher]"`

<a id="options-programs-mitsuki-steamPackage"></a>
## [`options.programs.mitsuki.steamPackage`](module.nix#L49)


This must be the same you use for your system, or two instances will conflict,
for example, if you configure steam through the nixos module, a good value is "osConfig.programs.steam.package"


**Type:** `null or package`

**Default:** `null`

**Example:** `"pkgs.steam or osConfig.programs.steam.package"`

<a id="options-programs-mitsuki-winePackages"></a>
## [`options.programs.mitsuki.winePackages`](module.nix#L59)


List of wine packages to be added for mitsuki to use.


**Type:** `list of package`

**Default:** `[ ]`

**Example:** `"[ pkgs.wineWow64Packages.full ]"`

<a id="options-programs-mitsuki-protonPackages"></a>
## [`options.programs.mitsuki.protonPackages`](module.nix#L68)


List of proton packages to be added for mitsuki to use with umu-launcher.


**Type:** `list of package`

**Default:** `[ ]`

**Example:** `"[ pkgs.proton-ge-bin ]"`

<a id="options-programs-mitsuki-defaultWinePackage"></a>
## [`options.programs.mitsuki.defaultWinePackage`](module.nix#L77)


Default wine/proton package used in the settings.


**Type:** `null or package`

**Default:** `null`

**Example:** `"pkgs.proton-ge-bin"`

<a id="options-programs-mitsuki-settings-mutableDefaults"></a>
## [`options.programs.mitsuki.settings.mutableDefaults`](module.nix#L88)


Wether configuration in `defaults.toml` can be updated by mitsuki.


**Type:** `boolean`

**Default:** `true`

<a id="options-programs-mitsuki-settings-defaults"></a>
## [`options.programs.mitsuki.settings.defaults`](module.nix#L96)


Configuration written to
`$XDG_CONFIG_HOME/mitsuki/defaults.toml`.


**Type:** `any`

**Default:** `{ }`

**Example:**

```nix
wine = {
  ntsync = true
  dxvk = true
  vkd3d = true
};

launch.env = {
  PROTON_USE_WAYLAND = "1";
};

graphics.mangohud = true;
system.gamemode = true;
```

<a id="options-programs-mitsuki-settings-mutableSettings"></a>
## [`options.programs.mitsuki.settings.mutableSettings`](module.nix#L120)


Wether configuration in `settings.toml` can be updated by mitsuki.


**Type:** `boolean`

**Default:** `true`

<a id="options-programs-mitsuki-settings-settings"></a>
## [`options.programs.mitsuki.settings.settings`](module.nix#L128)


Configuration written to
`$XDG_CONFIG_HOME/mitsuki/settings.toml`.


**Type:** `any`

**Default:** `{ }`

**Example:**

```nix
runners = [
  {
    name = "Proton-GE";
    kind = "proton";
    api_url = "https://api.github.com/repos/GloriousEggroll/proton-ge-custom/releases";
    asset_pattern = ".tar.gz";
    extract = "tar_gz";
  }
  {
    name = "Proton-Cachyos";
    kind = "proton";
    api_url = "https://api.github.com/repos/CachyOS/proton-cachyos/releases";
    asset_pattern = ".tar.xz";
    extract = "tar_xz";
  }
];

dll_packs = [
  {
    name = "DXVK";
    kind = "dxvk";
    api_url = "https://api.github.com/repos/doitsujin/dxvk/releases";
    asset_pattern = ".tar.gz";
    extract = "tar_gz";
  }
];
```

<a id="options-programs-mitsuki-settings-mutableApps"></a>
## [`options.programs.mitsuki.settings.mutableApps`](module.nix#L165)


Wether configuration in `app.toml` can be updated by mitsuki.


**Type:** `boolean`

**Default:** `true`

<a id="options-programs-mitsuki-settings-apps"></a>
## [`options.programs.mitsuki.settings.apps`](module.nix#L173)


Configuration written to
`$XDG_CONFIG_HOME/mitsuki/app.toml`.


**Type:** `any`

**Default:** `{ }`

**Example:**

```nix
theme = {
  follow_system_colors = false;
  colors = {
    bg = "#181825";
    surface = "#1e1e2e";
    accent = "#cba6f7";
    accentText = "#11111b";
    text = "#cdd6f4";
    error = "#f38ba8";
    success = "#a6e3a1";
    warning = "#f9e2af";
  };
};

display = {
  shell = "desktop";
};

console_mode = {
  background = "wave";
};
```

<a id="options-programs-mitsuki-settings-ui"></a>
## [`options.programs.mitsuki.settings.ui`](module.nix#L25)

> [!WARNING]
> This option was renamed. Use [`programs.mitsuki.settings.apps`](#options-programs-mitsuki-settings-apps) instead.

**Type:** `renamed option`

<a id="options-programs-mitsuki-settings-mutableUi"></a>
## [`options.programs.mitsuki.settings.mutableUi`](module.nix#L29)

> [!WARNING]
> This option was renamed. Use [`programs.mitsuki.settings.mutableApps`](#options-programs-mitsuki-settings-mutableApps) instead.

**Type:** `renamed option`

---
*Generated with [nix-options-doc](https://github.com/Thunderbottom/nix-options-doc)*
