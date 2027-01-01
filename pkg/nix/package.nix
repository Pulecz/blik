# blik for Nix (T-549, D-449), called by flake.nix. All features: Nix unstable has every library new enough.
# Without the tests: Nix starts a compiler for each core, for the tests of about 1 GB each, and a PC with 16 cores has no 16 GB
# for them (T-650). They are a build of their own, `testsOnly`, for whoever changes blik (pkg/nix/check.sh).
{
  lib,
  rustPlatform,
  pkg-config,
  makeShellWrapper,
  lld,
  libarchive,
  libdeflate,
  libglvnd,
  libheif,
  libjpeg_turbo,
  libjxl,
  libwebp,
  libx11,
  libxcursor,
  libxi,
  libxkbcommon,
  mesa,
  mpv-unwrapped,
  vulkan-loader,
  wayland,
  src,
  version,
  testsOnly ? false,
}:
let
  features = map (f: "blik/${f}") [
    "turbo"
    "avif-out"
    "heif"
    "libwebp"
    "png-squeeze"
    "jxl"
    "ipc"
    "http"
    "chrome-icons"
    "wasm"
    "video"
    "comics"
  ];
in
rustPlatform.buildRustPackage {
  pname = if testsOnly then "blik-tests" else "blik";
  inherit src version;
  cargoLock.lockFile = ../../Cargo.lock;

  nativeBuildInputs = [
    pkg-config
    makeShellWrapper
    lld
  ];
  buildInputs = [
    libdeflate
    libheif
    libjpeg_turbo
    libjxl
    libwebp
  ];

  # the plugins are WebAssembly; the Rust here comes without rust-lld
  env.CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_LINKER = "wasm-ld";

  buildNoDefaultFeatures = true;
  # the tests want the JPEG XL module alone
  buildType = if testsOnly then "debug" else "release";
  buildFeatures = lib.optionals (!testsOnly) features;
  cargoBuildFlags = [ "--package=blik-jxl" ] ++ lib.optional (!testsOnly) "--package=blik";

  doCheck = testsOnly;
  checkNoDefaultFeatures = true;
  checkFeatures = features;
  # the tests as cargo builds them on their own, their libraries without optimisation: with the release flags of the program
  # they took longer than the program itself
  checkType = "debug";
  cargoTestFlags = [
    "--no-fail-fast"
    ''--config=profile.dev.package."*".opt-level=0''
    "--package=blik"
    "--package=blik-core"
  ];
  # these three make a setuid file, which a Nix build may not
  checkFlags = [
    "--skip=an_edited_file_keeps_its_rights"
    "--skip=a_copy_keeps_the_rights_and_never_setuid"
    "--skip=a_new_file_opens_no_more_than_what_it_is_made_of"
  ];
  # the tests pack comic books with bsdtar, and open libarchive and the JPEG XL module, some through a blik beside it
  nativeCheckInputs = [ libarchive ];
  preCheck = ''
    install -D target/x86_64-unknown-linux-gnu/debug/libblik_jxl.so target/release/libblik_jxl.so
    export LD_LIBRARY_PATH=${lib.getLib libarchive}/lib
  '';

  # blik looks for its JPEG XL module beside itself, and opens the libraries named here while it runs. Where there is no
  # /run/opengl-driver (any distribution but NixOS) it gets the OpenGL of Mesa from here: AMD, Intel, or the processor.
  postInstall = lib.optionalString (!testsOnly) ''
    mkdir -p $out/libexec/blik
    mv $out/bin/blik $out/lib/libblik_jxl.so $out/libexec/blik/
    makeShellWrapper $out/libexec/blik/blik $out/bin/blik \
      --prefix LD_LIBRARY_PATH : ${
        lib.makeLibraryPath [
          libarchive
          libglvnd
          libx11
          libxcursor
          libxi
          libxkbcommon
          mpv-unwrapped
          vulkan-loader
          wayland
        ]
      } \
      --run '[ -e /run/opengl-driver ] || export __EGL_VENDOR_LIBRARY_FILENAMES=${mesa}/share/glvnd/egl_vendor.d/50_mesa.json LIBGL_DRIVERS_PATH=${mesa}/lib/dri GBM_BACKENDS_PATH=${mesa}/lib/gbm'
    install -Dm644 -t $out/share/applications pkg/blik.desktop pkg/blik-link.desktop
    install -Dm644 -t $out/share/icons/hicolor/scalable/apps pkg/icons/*.svg
    install -Dm644 -t $out/share/man/man1 pkg/blik.1
    install -Dm644 -t $out/share/doc/blik README.md MANUAL.md
    install -Dm644 crates/blik-core/default-config.toml $out/share/doc/blik/config.toml.example
    install -Dm644 -t $out/share/licenses/blik LICENSE crates/blik/assets/LICENSE-*
  '';

  meta = {
    description = "Keyboard-driven viewer for pictures and videos that sorts them into folders";
    homepage = "https://github.com/Pulecz/blik";
    license = lib.licenses.gpl3Plus;
    mainProgram = "blik";
    platforms = [ "x86_64-linux" ];
  };
}
