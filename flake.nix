{
  description = "ksic — local-first developer workspace";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  # Mesa for non-NixOS hosts, where Nix cannot see the system GPU driver.
  inputs.nixGL = {
    url = "github:nix-community/nixGL";
    inputs.nixpkgs.follows = "nixpkgs";
  };

  # Prebuilt packages from CI (.github/workflows/cache.yml); Nix asks before using them.
  nixConfig = {
    extra-substituters = [ "https://ksic.cachix.org" ];
    extra-trusted-public-keys = [ "ksic.cachix.org-1:Pw+xmlyL1s4Te9DmFLEWtgT0rzdspFQ3sx7AdOsQ3PU=" ];
  };

  outputs =
    { self, nixpkgs, nixGL }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f (import nixpkgs { inherit system; }));

      # GPUI dlopens Vulkan/EGL/xkbcommon, which ignores the linker's rpath, so the
      # dev shell and the package both need these on the loader path.
      runtimeLibs =
        pkgs:
        with pkgs;
        [
          libxkbcommon
          wayland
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
        ];

      # NixOS keeps the Mesa Vulkan ICDs and DRI drivers outside the package.
      openglRun = ''
        if [ -d /run/opengl-driver/lib ]; then
          export LD_LIBRARY_PATH="/run/opengl-driver/lib''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
          export LIBGL_DRIVERS_PATH="/run/opengl-driver/lib/dri''${LIBGL_DRIVERS_PATH:+:$LIBGL_DRIVERS_PATH}"
          if [ -z "''${VK_ICD_FILENAMES:-}" ]; then
            export VK_ICD_FILENAMES="$(ls /run/opengl-driver/share/vulkan/icd.d/*.json 2>/dev/null | paste -sd: -)"
          fi
        fi
      '';
    in
    {
      packages = nixpkgs.lib.genAttrs (builtins.filter (s: nixpkgs.lib.hasSuffix "-linux" s) systems) (
        system:
        let
          pkgs = import nixpkgs { inherit system; };
          ksic = self.packages.${system}.default;
        in
        {
          # `nix run github:quesadx/ksic#gl` on Arch, Fedora, Ubuntu...: ksic on nix's Mesa.
          # shortcut: Mesa only (AMD, Intel); proprietary NVIDIA needs nixGL's impure
          # `auto` wrapper, see README.
          gl = pkgs.writeShellScriptBin "ksic" ''
            exec ${nixGL.packages.${system}.nixGLIntel}/bin/nixGLIntel ${ksic}/bin/ksic "$@"
          '';

          default = pkgs.rustPackages_1_100.rustPlatform.buildRustPackage {
            pname = "ksic";
            version = "0.1.0-preview";
            src = ./.;
            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [ "--package" "app-ui" ];

            # scripts/check.sh is the test gate; a Nix check would rebuild every
            # test target against a separate release profile.
            doCheck = false;

            nativeBuildInputs = with pkgs; [
              makeWrapper
              pkg-config
              cmake
              wayland-scanner
            ];
            buildInputs = runtimeLibs pkgs ++ (with pkgs; [ sqlite zlib ]);

            postInstall = ''
              mv $out/bin/app-ui $out/bin/ksic
              install -Dm644 resources/ksic.desktop $out/share/applications/ksic.desktop
              install -Dm644 resources/branding/ksic/original/vector/ksic_original.svg $out/share/icons/hicolor/scalable/apps/ksic.svg

              # One glibc malloc arena: per-thread arenas each kept a peak copy of
              # background loads (D-0056).
              wrapProgram $out/bin/ksic \
                --set-default MALLOC_ARENA_MAX 1 \
                --prefix LD_LIBRARY_PATH : ${pkgs.lib.makeLibraryPath (runtimeLibs pkgs)} \
                --run '${openglRun}'
            '';

            meta = {
              description = "Local-first Markdown notes, calendar, tasks and projects";
              mainProgram = "ksic";
            };
          };
        }
      );

      devShells = forAllSystems (
        pkgs:
        let
          linuxLibs = pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux (
            runtimeLibs pkgs
            ++ (with pkgs; [
              wayland-protocols
              wayland-scanner
              grim
              wayland-utils
              xdotool
            ])
          );
        in
        {
          default = pkgs.mkShell {
            packages =
              (with pkgs; [
                rustPackages_1_100.rustc
                rustPackages_1_100.cargo
                rustPackages_1_100.rustfmt
                rustPackages_1_100.clippy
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
                # Web build (D-0058): must match the locked wasm-bindgen crate (0.2.130).
                wasm-bindgen-cli
                python3
                # rustc from nixpkgs has no bundled rust-lld, which the wasm link needs.
                lld
              ])
              ++ [
                # `run` builds and launches the app; extra args pass through.
                (pkgs.writeShellScriptBin "run" ''
                  exec cargo run -p app-ui -- "$@"
                '')
                # `run-with-toolbar` keeps the in-app window bar even when the
                # compositor keeps server-side decorations.
                (pkgs.writeShellScriptBin "run-with-toolbar" ''
                  exec env KSIC_WINDOW_BAR=1 cargo run -p app-ui -- "$@"
                '')
                # `run-web` builds the browser bundle and serves it (D-0058).
                (pkgs.writeShellScriptBin "run-web" ''
                  exec "$(git rev-parse --show-toplevel)/scripts/dev-web.sh" "$@"
                '')
              ]
              ++ linuxLibs;

            # Web build (D-0058): SQLite's C for wasm32 needs a clang with the wasm
            # target; the host gcc cannot emit it.
            CC_wasm32_unknown_unknown = "${pkgs.llvmPackages.clang-unwrapped}/bin/clang";
            AR_wasm32_unknown_unknown = "${pkgs.llvmPackages.llvm}/bin/llvm-ar";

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
              echo "ksic dev shell — $(rustc --version)" >&2
            '';
          };
        }
      );
    };
}
