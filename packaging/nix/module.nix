self:
{
  lib,
  pkgs,
  config,
  ...
}:

let
  inherit (lib)
  mkOption
  mkEnableOption
  mkPackageOption
  types
  mkIf
  optional
  literalExpression
  ;

  cfg = config.programs.mitsuki;
  tomlFormat = pkgs.formats.toml { };
in
{
  imports = [
    (lib.mkRenamedOptionModule [ "programs" "omikuji" ] [ "programs" "mitsuki" ])
    (lib.mkRenamedOptionModule
      [ "programs" "mitsuki" "settings" "ui" ]
      [ "programs" "mitsuki" "settings" "apps" ]
    )
    (lib.mkRenamedOptionModule
      [ "programs" "mitsuki" "settings" "mutableUi" ]
      [ "programs" "mitsuki" "settings" "mutableApps" ]
    )
  ];
  
  options.programs.mitsuki = {
    enable = mkEnableOption "mitsuki";
    package = mkPackageOption self.packages.${pkgs.stdenv.hostPlatform.system} "mitsuki" { nullable = true; };

    extraPackages = mkOption {
      type = with types; listOf package;
      default = [ ];
      example = "with pkgs; [mangohud winetricks gamescope gamemode umu-launcher]";
      description = ''
        List of packages to pass as extraPkgs to lutris.
        Please note runners are not detected properly this way, use a proper option for those.
      '';
    };

    steamPackage = mkOption {
      type = with types; nullOr package;
      default = null;
      example = "pkgs.steam or osConfig.programs.steam.package";
      description = ''
        This must be the same you use for your system, or two instances will conflict,
        for example, if you configure steam through the nixos module, a good value is "osConfig.programs.steam.package"
      '';
    };

    winePackages = mkOption {
      type = with types; listOf package;
      default = [ ];
      example = "[ pkgs.wineWow64Packages.full ]";
      description = ''
        List of wine packages to be added for mitsuki to use.
      '';
    };

    protonPackages = mkOption {
      type = with types; listOf package;
      default = [ ];
      example = "[ pkgs.proton-ge-bin ]";
      description = ''
        List of proton packages to be added for mitsuki to use with umu-launcher.
      '';
    };

    defaultWinePackage = mkOption {
      type = with types; nullOr package;
      default = null;
      example = "pkgs.proton-ge-bin";
      description = ''
        Default wine/proton package used in the settings.
      '';
    };

    settings = {

      mutableDefaults = mkOption {
        type = types.bool;
        default = true;
        description = ''
          Wether configuration in `defaults.toml` can be updated by mitsuki.
        '';
      };

      defaults = mkOption {
        inherit (tomlFormat) type;
        default = { };
        example = literalExpression ''
          wine = {
            ntsync = true
            dxvk = true
            vkd3d = true
            d3d_extras = true
          };

          launch.env = {
            PROTON_USE_WAYLAND = "1";
          };

          graphics.mangohud = true;
          system.gamemode = true;
        '';
        description = ''
          Configuration written to
          {file}`$XDG_CONFIG_HOME/mitsuki/defaults.toml`.
        '';
      };

      mutableSettings = mkOption {
        type = types.bool;
        default = true;
        description = ''
          Wether configuration in `settings.toml` can be updated by mitsuki.
        '';
      };

      settings = mkOption {
        inherit (tomlFormat) type;
        default = { };
        example = literalExpression ''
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
        '';
        description = ''
          Configuration written to
          {file}`$XDG_CONFIG_HOME/mitsuki/settings.toml`.
        '';
      };

      mutableApps = mkOption {
        type = types.bool;
        default = true;
        description = ''
          Wether configuration in `app.toml` can be updated by mitsuki.
        '';
      };

      apps = mkOption {
        inherit (tomlFormat) type;
        default = { };
        example = literalExpression ''
          language = "system";
          library = {
            card_zoom = 1.0;
            card_spacing = 16;
            card_elevation = true;
            unload_store_pages = true;
          };
        '';
        description = ''
          Configuration written to
          {file}`$XDG_CONFIG_HOME/mitsuki/app.toml`.
        '';
      };
      
      mutableTheme = mkOption {
        type = types.bool;
        default = true;
        description = ''
          Wether configuration in `theme.toml` can be updated by mitsuki.
        '';
      };

      theme = mkOption {
        inherit (tomlFormat) type;
        default = { };
        example = literalExpression ''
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
        '';
        description = ''
          Configuration written to
          {file}`$XDG_CONFIG_HOME/mitsuki/theme.toml`.
        '';
      };
    };
  };

  config = let
    formatWineName = (package: lib.toLower package.name);

    defaultSettingsMerged = lib.recursiveUpdate
      (lib.optionalAttrs (cfg.settings.defaults != { }) cfg.settings.defaults)
      (lib.optionalAttrs (cfg.defaultWinePackage != null) {
        wine.version = formatWineName cfg.defaultWinePackage;
      });

    # Merges already existing config file (or empty toml if it doesn't exists)
    # with the config generated by options and saves the file.
    impureConfigMerger = initialConfig: generatedConfig: ''
      mkdir -p '${builtins.dirOf initialConfig}'
      ${lib.getExe pkgs.nushell} -c "
      if ('${initialConfig}' | path exists) { open '${initialConfig}' } else { ' ' | from toml }
      | merge deep (open ${generatedConfig} | from toml)
      | save ${initialConfig} -f
      "
    '';

    impureConfigActivation = initialConfig: generatedConfig: (lib.hm.dag.entryAfter [ "linkGeneration" ] (
      impureConfigMerger initialConfig generatedConfig
    ));

    defaultsToml = tomlFormat.generate "mitsuki-config-defaults" defaultSettingsMerged;
    settingsToml = tomlFormat.generate "mitsuki-config-settings" cfg.settings.settings;
    appsToml = tomlFormat.generate "mitsuki-config-apps" cfg.settings.apps;
    themeToml = tomlFormat.generate "mitsuki-config-theme" cfg.settings.theme;
  in
  mkIf cfg.enable
  {
    home = {
      packages = mkIf (cfg.package != null) [
        (cfg.package.override {
          extraPkgs = (_prev: cfg.extraPackages ++ (optional (cfg.steamPackage != null) cfg.steamPackage));
        })
      ];

      activation = {
        # Generating settings
        mitsukiDefaultsSettings = mkIf (defaultSettingsMerged != { } && cfg.settings.mutableDefaults) (impureConfigActivation "${config.xdg.configHome}/mitsuki/defaults.toml" defaultsToml);
        mitsukiSettingsSettings = mkIf (cfg.settings.settings != { } && cfg.settings.mutableSettings) (impureConfigActivation "${config.xdg.configHome}/mitsuki/settings.toml" settingsToml);
        mitsukiAppsSettings = mkIf (cfg.settings.apps != { } && cfg.settings.mutableApps) (impureConfigActivation "${config.xdg.configHome}/mitsuki/app.toml" appsToml);
        mitsukiThemeSettings = mkIf (cfg.settings.theme != { } && cfg.settings.mutableTheme) (impureConfigActivation "${config.xdg.configHome}/mitsuki/theme.toml" themeToml);
      };
    };

    xdg.configFile = {
      "mitsuki/defaults.toml" = mkIf (defaultSettingsMerged != { } && !cfg.settings.mutableDefaults) {
        source = defaultsToml;
      };

      "mitsuki/settings.toml" = mkIf (cfg.settings.settings != { } && !cfg.settings.mutableSettings) {
        source = settingsToml;
      };

      "mitsuki/app.toml" = mkIf (cfg.settings.apps != { } && !cfg.settings.mutableApps) {
        source = appsToml;
      };
      
      "mitsuki/theme.toml" = mkIf (cfg.settings.theme != { } && !cfg.settings.mutableTheme) {
        source = themeToml;
      };
    };

    xdg.dataFile =
    let
      buildWineLink =
        packages:
        map (
          # lutris seems to not detect wine/proton if the name has some caps
          package:
          (lib.nameValuePair "mitsuki/components/runners/${formatWineName package}" {
            source = package;
          })
        ) packages;

      protonPackages = map (proton: proton.steamcompattool)
          (cfg.protonPackages ++ (lib.lists.optionals (cfg.defaultWinePackage != null) [ cfg.defaultWinePackage.steamcompattool ]));
    in
    lib.listToAttrs (
        buildWineLink cfg.winePackages
        ++ buildWineLink protonPackages
        );
  };
}
