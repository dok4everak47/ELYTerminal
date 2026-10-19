{
  description = "ELYTerminal — a terminal on GPUI and Ely components";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.05";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, rust-overlay }: let
    system = "aarch64-darwin";
    pkgs = import nixpkgs {
      inherit system;
      overlays = [ rust-overlay.overlays.default ];
    };
    # The toolchain rust-toolchain.toml names, so the two cannot drift.
    toolchain = (builtins.fromTOML (builtins.readFile ./rust-toolchain.toml)).toolchain;
    rustToolchain = pkgs.rust-bin.stable.${toolchain.channel}.default.override {
      extensions = toolchain.components;
    };
  in {
    devShells.${system}.default = pkgs.mkShell {
      packages = [ rustToolchain ];
    };
  };
}
