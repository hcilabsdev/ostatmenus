{
  description = "OpenStatMenus — Pure-Rust system monitor, triage playbook, network analyzer & MCP server";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, flake-utils }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs { inherit system; };
      in {
        packages.default = pkgs.rustPlatform.buildRustPackage {
          pname = "openstatmenus";
          version = "0.3.1";
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;
          buildAndTestSubdir = "crates/ostat-app";
          nativeBuildInputs = [ pkgs.pkg-config ];
          buildInputs = [ pkgs.sqlite ]
            ++ pkgs.lib.optionals pkgs.stdenv.isDarwin (with pkgs.darwin.apple_sdk.frameworks; [
              AppKit
              CoreFoundation
              CoreGraphics
              CoreText
              Foundation
              IOKit
              Metal
              QuartzCore
            ]);
          meta = with pkgs.lib; {
            description = "Pure-Rust system monitor, triage playbook, network analyzer & MCP server";
            homepage = "https://github.com/hcilabsdev/ostatmenus";
            license = licenses.asl20;
            mainProgram = "ostatmenus";
          };
        };

        apps.default = flake-utils.lib.mkApp {
          drv = self.packages.${system}.default;
          name = "ostatmenus";
        };
      });
}
