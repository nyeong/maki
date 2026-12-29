{
  pkgs,
  rust-overlay,
  src,
  rev,
}:
let
  version = (builtins.fromTOML (builtins.readFile (src + "/Cargo.toml"))).package.version;
  maki = pkgs.rustPlatform.buildRustPackage {
    pname = "maki";
    inherit version src;
    cargoLock.lockFile = src + "/Cargo.lock";
  };

  helixGrammar = pkgs.runCommandCC "helix-maki-grammar-${version}" { } ''
    mkdir -p "$out"
    cc -shared -fPIC -I${src}/grammar/src \
      ${src}/grammar/src/parser.c -o "$out/maki.so"
  '';

  rust = (pkgs.extend rust-overlay.overlays.default).rust-bin.stable.latest.minimal.override {
    targets = [ "wasm32-wasip2" ];
  };
  zedRustPlatform = pkgs.makeRustPlatform {
    cargo = rust;
    rustc = rust;
  };
  zedExtension = zedRustPlatform.buildRustPackage {
    pname = "maki-zed";
    inherit version src;
    cargoRoot = "editors/zed";
    cargoLock.lockFile = src + "/editors/zed/Cargo.lock";
    nativeBuildInputs = [ pkgs.emscripten ];

    buildPhase = ''
      runHook preBuild
      cargo build --manifest-path editors/zed/Cargo.toml --offline --release --target wasm32-wasip2 --target-dir zed-target
      emcc -Oz -s SIDE_MODULE=2 -s EXPORTED_FUNCTIONS=_tree_sitter_maki \
        -Igrammar/src grammar/src/parser.c -o maki.wasm
      runHook postBuild
    '';
    doCheck = false;
    dontStrip = true;

    installPhase = ''
      runHook preInstall
      mkdir -p "$out/languages/maki" "$out/grammars"
      cp editors/zed/extension.toml "$out/"
      cat >> "$out/extension.toml" <<'TOML'

      [grammars.maki]
      repository = "https://git.eska.nyeong.me/nyeong/maki.git"
      rev = "${rev}"
      path = "grammar"
      TOML
      cp zed-target/wasm32-wasip2/release/maki_zed.wasm "$out/extension.wasm"
      cp maki.wasm "$out/grammars/"
      cp editors/zed/languages/maki/config.toml grammar/queries/{highlights,outline}.scm "$out/languages/maki/"
      runHook postInstall
    '';
  };

in
{
  default = maki;
  inherit maki;
  helix-grammar = helixGrammar;
  zed-extension = zedExtension;
}
