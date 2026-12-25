# For nix without flakes: nix-build (the window), nix-build -A cli. Uses flake.nix through flake-compat.
let
  lock = builtins.fromJSON (builtins.readFile ./flake.lock);
  nixpkgs = fetchTarball {
    url = "https://github.com/NixOS/nixpkgs/archive/${lock.nodes.nixpkgs.locked.rev}.tar.gz";
    sha256 = lock.nodes.nixpkgs.locked.narHash;
  };
  flake = import ./flake.nix;
  outputs = flake.outputs { self = outputs; nixpkgs = import "${nixpkgs}/flake.nix" // { legacyPackages = builtins.mapAttrs (s: _: import nixpkgs { system = s; }) (builtins.listToAttrs (map (s: { name = s; value = null; }) [ "x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin" ])); lib = (import nixpkgs { }).lib; }; };
in
outputs.packages.${builtins.currentSystem}
