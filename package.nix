# Written the way nixpkgs expects, so it can be sent there as it is. flake.nix
# calls it with the working tree as `source`; the fetched source is for nixpkgs.
{
  lib,
  rustPlatform,
  fetchFromGitHub,
  pkg-config,
  alsa-lib,
  fontconfig,
  pipewire,
  ffmpeg_7-headless,
  libGL,
  libxkbcommon,
  wayland,
  libxcb,
  libx11,
  libxcursor,
  libxi,
  libxrender,
  source ? fetchFromGitHub {
    owner = "schotman-development";
    repo = "fonoteca-client";
    rev = "1faed1ba9ffbf5a491e1bdbae9ebf670b142e650";
    hash = "sha256-LyhBAElvcQ2pji3uMDUf1cyxKT0nanEuhXsWXK9YZDM=";
  },
}:

let
  appId = "io.github.schotman_development.fonoteca";
  # The FFmpeg the app is tested with, without its GPL parts.
  ffmpeg = ffmpeg_7-headless.override {
    withGPL = false;
    withVersion3 = false;
  };
  # Loaded by the window system at run time rather than linked.
  windowing = [
    libGL
    libxkbcommon
    wayland
    libxcb
    libx11
    libxcursor
    libxi
    libxrender
  ];
  linked = [
    alsa-lib
    fontconfig
    pipewire
  ];
in
rustPlatform.buildRustPackage {
  pname = "fonoteca-client";
  version = "0.0.0";

  src = source;

  cargoLock.lockFile = "${source}/Cargo.lock";

  cargoBuildFlags = [
    "-p"
    "fonoteca-client"
    "--bin"
    "fonoteca-client"
  ];

  nativeBuildInputs = [
    pkg-config
    rustPlatform.bindgenHook
  ];

  buildInputs = [ ffmpeg ] ++ linked;

  # The tests need a music server and a sound card; they run in development.
  doCheck = false;

  postInstall = ''
    install -Dm644 packaging/linux/${appId}.desktop -t $out/share/applications
    install -Dm644 packaging/linux/${appId}.metainfo.xml -t $out/share/metainfo
    mkdir -p $out/share/icons
    cp -r packaging/linux/hicolor $out/share/icons/
  '';

  postFixup = ''
    patchelf --add-rpath ${lib.makeLibraryPath windowing} $out/bin/fonoteca-client
  '';

  # What packaging/nix packs and installs the built app with.
  passthru = {
    inherit ffmpeg;
    libraries = linked ++ windowing;
  };

  meta = {
    description = "A music player for OpenSubsonic servers";
    homepage = "https://github.com/schotman-development/fonoteca-client";
    license = lib.licenses.mit;
    mainProgram = "fonoteca-client";
    platforms = lib.platforms.linux;
    maintainers = [
      {
        name = "Chris";
        github = "SchotjeChrisman";
        githubId = 213425916;
      }
    ];
  };
}
