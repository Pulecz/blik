# blik for Nix (T-549, D-449), called by flake.nix. All features: Nix unstable has every library new enough.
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
}:
rustPlatform.buildRustPackage {
  pname = "blik";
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
  buildFeatures = map (f: "blik/${f}") [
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
  cargoBuildFlags = [
    "--package=blik"
    "--package=blik-jxl"
  ];
  cargoTestFlags = [
    "--package=blik"
    "--package=blik-core"
  ];
  # the tests pack comic books with bsdtar, and open libarchive and the JPEG XL module
  nativeCheckInputs = [ libarchive ];
  preCheck = ''
    install -D target/*/release/libblik_jxl.so target/release/libblik_jxl.so
    export LD_LIBRARY_PATH=${lib.getLib libarchive}/lib
  '';

  # blik looks for its JPEG XL module beside itself, and opens the libraries named here while it runs. Where there is no
  # /run/opengl-driver (any distribution but NixOS) it gets the OpenGL of Mesa from here: AMD, Intel, or the processor.
  postInstall = ''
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
    install -Dm644 -t $out/share/applications pkg/blik.desktop
    install -Dm644 -t $out/share/icons/hicolor/scalable/apps pkg/icons/*.svg
    install -Dm644 -t $out/share/doc/blik README.md MANUAL.md
    install -Dm644 crates/blik-core/default-config.toml $out/share/doc/blik/config.toml.example
    install -Dm644 -t $out/share/licenses/blik LICENSE crates/blik/assets/LICENSE-*
  '';

  meta = {
    description = "Keyboard-driven viewer for pictures and videos that sorts them into folders";
    homepage = "https://git.pulec.foo/blik";
    license = lib.licenses.gpl3Plus;
    mainProgram = "blik";
    platforms = [ "x86_64-linux" ];
  };
}
