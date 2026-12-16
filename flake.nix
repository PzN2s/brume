{
  description = "brume - interactive generative Braille TUI synced with RehamPrism";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAllSystems (pkgs: {
        default = pkgs.rustPlatform.buildRustPackage {
          pname = "brume";
          version = "1.0.0-stable";
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;
          nativeBuildInputs = [ pkgs.makeWrapper ];
          postInstall = ''
            wrapProgram $out/bin/brume \
              --prefix PATH : ${pkgs.lib.makeBinPath [
                pkgs.pipewire
                pkgs.wireplumber
                pkgs.playerctl
                pkgs.wl-clipboard
                pkgs.libnotify
                pkgs.curl
              ]}
          '';
        };
      });

      devShells = forAllSystems (pkgs: {
        default = pkgs.mkShell {
          buildInputs = with pkgs; [
            rustc
            cargo
            rustfmt
            clippy
            pipewire
            wireplumber
            playerctl
          ];
        };
      });
    };
}
