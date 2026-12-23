{
  # blik with Nix, on NixOS or any distribution (T-549): nix run github:Pulecz/blik/v0.7.0 -- PICTURE
  # The libraries are those of the nixpkgs in flake.lock; `nix flake update` moves it, then pkg/nix/check.sh.
  description = "blik, a keyboard-driven viewer for pictures and videos that sorts them into folders";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      system = "x86_64-linux";
      version = (nixpkgs.lib.importTOML ./Cargo.toml).workspace.package.version;
    in
    {
      packages.${system} = rec {
        blik = nixpkgs.legacyPackages.${system}.callPackage ./pkg/nix/package.nix {
          src = self;
          inherit version;
        };
        default = blik;
      };
    };
}
