{
  description = "1Studio: 1C:Enterprise bases, releases, cf/cfe/epf <-> XML <-> EDT conversion, .1CD reading and BSL checks";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin" ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      version = (builtins.fromTOML (builtins.readFile ./apps/1studio/Cargo.toml)).package.version;

      build = pkgs: { pname, packages, bins, wrapGui ? false }:
        let
          lib = pkgs.lib;
          # what egui/winit and wgpu/glow open with dlopen at run time (not linked): on NixOS they are not in
          # /usr/lib, so the window gets them through LD_LIBRARY_PATH
          guiLibs = with pkgs; [
            libGL vulkan-loader wayland libxkbcommon
            xorg.libX11 xorg.libXcursor xorg.libXrandr xorg.libXi
          ];
        in
        pkgs.rustPlatform.buildRustPackage {
          inherit pname version;
          src = lib.cleanSource ./.;
          cargoLock = {
            lockFile = ./Cargo.lock;
            outputHashes = {
              "tree-sitter-bsl-0.1.7" = "sha256-rgYvj0icQzHA3lrG6wJlDyp6wov5NUDt8ndwakRwqgk=";
            };
          };
          cargoBuildFlags = lib.concatMap (p: [ "-p" p ]) packages;
          # the tests run in CI (cargo test); here only the build
          doCheck = false;
          # SQLite of the system for libsqlite3-sys when its bundled copy is not built (the Nix sandbox)
          buildInputs = [ pkgs.sqlite ];
          nativeBuildInputs = [ pkgs.pkg-config ] ++ lib.optionals (wrapGui && pkgs.stdenv.isLinux) [ pkgs.makeWrapper ];
          postInstall = lib.optionalString (wrapGui && pkgs.stdenv.isLinux) ''
            wrapProgram $out/bin/1studio --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath guiLibs}
            install -Dm644 apps/1studio/packaging/1studio.desktop $out/share/applications/1studio.desktop
            install -Dm644 assets/icon-256.png $out/share/icons/hicolor/256x256/apps/1studio.png
          '' + ''
            for b in $out/bin/*; do
              case "$(basename "$b")" in ${lib.concatStringsSep "|" bins}) ;; *) rm -f "$b" ;; esac
            done
          '';
          meta = {
            description = "1Studio";
            homepage = "https://github.com/adxamjon97/1studio";
            license = with lib.licenses; [ mit lgpl3Plus ];
            mainProgram = builtins.head bins;
            platforms = systems;
          };
        };
    in
    {
      packages = forAll (pkgs: rec {
        # the window (it also runs every command of the CLI: 1studio <command>)
        gui = build pkgs { pname = "1studio"; packages = [ "onestudio" "onestudio-cli" ]; bins = [ "1studio" "1studio-cli" ]; wrapGui = true; };
        cli = build pkgs { pname = "1studio-cli"; packages = [ "onestudio-cli" ]; bins = [ "1studio-cli" ]; };
        default = gui;
      });

      apps = forAll (pkgs: let p = self.packages.${pkgs.stdenv.hostPlatform.system}; in {
        default = { type = "app"; program = "${p.gui}/bin/1studio"; };
        cli = { type = "app"; program = "${p.cli}/bin/1studio-cli"; };
      });

      devShells = forAll (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [ cargo rustc clippy rustfmt rust-analyzer pkg-config ];
          LD_LIBRARY_PATH = pkgs.lib.optionalString pkgs.stdenv.isLinux (pkgs.lib.makeLibraryPath (with pkgs; [
            libGL vulkan-loader wayland libxkbcommon xorg.libX11 xorg.libXcursor xorg.libXrandr xorg.libXi
          ]));
        };
      });
    };
}
