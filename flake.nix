{
  description = "sic — local-first developer workspace";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f (import nixpkgs { inherit system; }));
    in
    {
      devShells = forAllSystems (
        pkgs:
        let
          linuxLibs = pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux (
            with pkgs;
            [
              libxkbcommon
              wayland
              wayland-protocols
              wayland-scanner
              vulkan-loader
              libGL
              fontconfig
              freetype
              expat
              alsa-lib
              libx11
              libxcursor
              libxrandr
              libxi
              libxext
              libxcb
              grim
              wayland-utils
            ]
          );
        in
        {
          default = pkgs.mkShell {
            packages =
              (with pkgs; [
                rustc
                cargo
                rustfmt
                clippy
                pkg-config
                cmake
                gnumake
                stdenv.cc
                git
                ripgrep
                jq
                cargo-nextest
                cargo-deny
                cargo-audit
                cargo-machete
              ])
              ++ linuxLibs;

            shellHook = ''
              echo "sic dev shell — $(rustc --version)" >&2
            '';
          };
        }
      );
    };
}
