# Installation

This is how you install mitsuki. Pick whatever fits your setup, cutie pie~

## Arch (AUR)

```sh
yay -S mitsuki-bin   # prebuilt
yay -S mitsuki-git   # builds from latest source
```

## Fedora (COPR)

```sh
sudo dnf copr enable reakjra/mitsuki
sudo dnf install mitsuki
```

Fedora 43 and 44. Or grab the `.rpm` from the [releases page](https://github.com/mitsuki-launcher/mitsuki/releases).

## Flatpak

Not on Flathub yet. There is a signed repository instead:

```sh
flatpak remote-add --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
flatpak remote-add --if-not-exists mitsuki https://mitsuki-launcher.github.io/mitsuki/flatpak/index.flatpakrepo
flatpak install mitsuki io.github.reakjra.mitsuki
```

Flathub is required as well: mitsuki builds on the KDE and Wine runtimes, which are hosted there.

A single `.flatpak` bundle is also attached to every [release](https://github.com/mitsuki-launcher/mitsuki/releases).

```sh
flatpak install mitsuki.flatpak
```

## Nix

> For flake issues, mention @claymorwan when opening a issue.

On NixOS with flakes, add the input:

```nix
# flake.nix
inputs.mitsuki = {
    url = "github:mitsuki-launcher/mitsuki";
    inputs.nixpkgs.follows = "nixpkgs";
};
```

Then install via the Home Manager module (recommended) or as a package:

```nix
# home-manager module
programs.mitsuki.enable = true;

# or as a package (NixOS or home-manager)
environment.systemPackages = [
    inputs.mitsuki.packages.${pkgs.stdenv.hostPlatform.system}.default
];
```

To skip compiling, add the Cachix cache:

```nix
nix.settings = {
    substituters = [ "https://omikuji.cachix.org" ];
    trusted-substituters = [ "https://omikuji.cachix.org" ];
    trusted-public-keys = [ "omikuji.cachix.org-1:dS6sbpMxarHWIIk3y0R7KXz3eVHUg1lo/y3gMbv4JhM=" ];
};
```

Or run it without installing:

```sh
nix run github:mitsuki-launcher/mitsuki
```

## From source

Needs Rust (2024 edition), Qt 6.7+, `pkgconf`, and `cmake`.

```sh
git clone https://github.com/mitsuki-launcher/mitsuki.git
cd mitsuki
cargo build --release
./target/release/mitsuki
```
