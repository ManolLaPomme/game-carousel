{
  lib,
  rustPlatform,
  pkg-config,
  wrapGAppsHook4,
  makeShellWrapper,
  gtk4,
  gtk4-layer-shell,
  libadwaita,
}:

rustPlatform.buildRustPackage {
  pname = "game-carousel";
  version = (lib.importTOML ./Cargo.toml).package.version;
  src = lib.fileset.toSource {
    root = ./.;
    fileset = lib.fileset.unions [ ./Cargo.toml ./Cargo.lock ./src ./data ];
  };
  cargoLock.lockFile = ./Cargo.lock;

  nativeBuildInputs = [
    pkg-config
    (wrapGAppsHook4.override { makeWrapper = makeShellWrapper; })
  ];
  buildInputs = [ gtk4 gtk4-layer-shell libadwaita ];

  postInstall = ''
    install -Dm644 -t $out/share/applications data/*.desktop
    install -Dm644 -t $out/share/icons/hicolor/scalable/apps data/*.svg
  '';
  # The wrapper changes these variables: remember them, so that launched programs get them back.
  preFixup = ''
    remember='for v in XDG_DATA_DIRS GIO_EXTRA_MODULES GDK_PIXBUF_MODULE_FILE; do export "GAME_CAROUSEL_RESTORE_$v=''${!v-}"; done'
    gappsWrapperArgs=(--run "$remember" "''${gappsWrapperArgs[@]}")
  '';

  meta = {
    description = "Keyboard-driven, see-through carousel to start your game launchers";
    license = lib.licenses.mit;
    platforms = lib.platforms.linux;
    mainProgram = "game-carousel";
  };
}
