# What this project needs to build and test, in a Linux with the usual directories: `nix run .` opens a shell in it,
# `nix run . -- -c 'just test'` runs one command. Rust itself comes through rustup, as rust-toolchain.toml says.
{
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { nixpkgs, ... }:
    let
      pkgs = nixpkgs.legacyPackages.x86_64-linux;
    in {
      packages.x86_64-linux.default = pkgs.buildFHSEnv {
        name = "blood-contact";
        targetPkgs = p: with p; [
          rustup just uv git curl
          gcc clang lld binutils glibc.dev
          nodejs wabt python3
        ];
        runScript = "bash";
      };
    };
}
