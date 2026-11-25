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
              xdotool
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
              # GPUI loads Vulkan/EGL at runtime via dlopen, which does not use the
              # linker's rpath. Put the dev-shell libraries on the loader path.
              export LD_LIBRARY_PATH="${pkgs.lib.makeLibraryPath linuxLibs}''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
              # NixOS keeps the Mesa Vulkan ICDs and DRI drivers outside the shell.
              if [ -d /run/opengl-driver/lib ]; then
                export LD_LIBRARY_PATH="/run/opengl-driver/lib:$LD_LIBRARY_PATH"
                export LIBGL_DRIVERS_PATH="/run/opengl-driver/lib/dri''${LIBGL_DRIVERS_PATH:+:$LIBGL_DRIVERS_PATH}"
                if [ -z "''${VK_ICD_FILENAMES:-}" ]; then
                  export VK_ICD_FILENAMES="$(ls /run/opengl-driver/share/vulkan/icd.d/*.json 2>/dev/null | paste -sd: -)"
                fi
              fi
              echo "sic dev shell — $(rustc --version)" >&2
            '';
          };
        }
      );
    };
}
