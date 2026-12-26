{
  description = "Keyboard-driven, see-through carousel to start your game launchers";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  outputs =
    { nixpkgs, ... }:
    let
      each = f: nixpkgs.lib.genAttrs [ "x86_64-linux" "aarch64-linux" ] (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = each (pkgs: {
        default = pkgs.callPackage ./package.nix { };
      });
      devShells = each (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [
            cargo rustc rustfmt clippy pkg-config gtk4 gtk4-layer-shell libadwaita
            # tests/keyboard.sh
            bubblewrap dbus xvfb-run openbox xdotool imagemagick sway wtype grim
          ];
        };
      });
    };
}
