<p align="center">
  <img src="packaging/linux/hicolor/256x256/apps/io.github.schotman_development.fonoteca.png" width="96" height="96" alt="">
</p>

<h1 align="center">Fonoteca Client</h1>

<p align="center">
  <strong>A music player for Fonoteca and other OpenSubsonic servers, for Android, Linux and macOS.</strong>
</p>

<p align="center">
  Browse your library the way Roon does: every name leads somewhere, from an
  album to its performers, from a composer to their works, and back.
</p>

<p align="center">
  <a href="https://github.com/schotman-development/fonoteca-client/releases/tag/edge"><img alt="Edge build" src="https://img.shields.io/github/v/release/schotman-development/fonoteca-client?include_prereleases&display_name=release&label=edge"></a>
  <a href="https://github.com/schotman-development/fonoteca-client/actions/workflows/rolling-release.yml"><img alt="Build" src="https://img.shields.io/github/actions/workflow/status/schotman-development/fonoteca-client/rolling-release.yml?branch=main&label=build"></a>
  <img alt="OpenSubsonic" src="https://img.shields.io/badge/OpenSubsonic-client-E76F00">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024-000000?logo=rust&logoColor=white">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-blue"></a>
</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="#install">Install</a> ·
  <a href="#servers">Servers</a> ·
  <a href="#development">Development</a> ·
  <a href="#roadmap">Roadmap</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

---

> [!NOTE]
> Early development. The app browses and organizes your library. It plays
> music on Linux so far; Android and macOS follow.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/desktop-album-dark.webp">
    <img src="docs/screenshots/desktop-album-light.webp" width="49.5%" alt="An album of violin concertos, its tracks grouped under each work with the composer, performers and recording date">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/desktop-home-dark.webp">
    <img src="docs/screenshots/desktop-home-light.webp" width="49.5%" alt="The home page with the library's counts and the newest albums">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/desktop-artist-dark.webp">
    <img src="docs/screenshots/desktop-artist-light.webp" width="49.5%" alt="An artist page with a photo, a biography and the artist's albums">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/desktop-compositions-dark.webp">
    <img src="docs/screenshots/desktop-compositions-light.webp" width="49.5%" alt="The compositions table with composer, date, period, form and number of performances">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/phone-home-dark.webp">
    <img src="docs/screenshots/phone-home-light.webp" width="24%" alt="The home page on a phone">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/phone-albums-dark.webp">
    <img src="docs/screenshots/phone-albums-light.webp" width="24%" alt="The albums grid on a phone">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/phone-drawer-dark.webp">
    <img src="docs/screenshots/phone-drawer-light.webp" width="24%" alt="The navigation drawer on a phone">
  </picture>
</p>

## Features

- **Your whole library.** Albums, artists, tracks, composers, compositions,
  folders and playlists, with a filter on the long lists and a choice of
  columns on the tables.
- **Classical music done right.** On an album, the tracks of one work sit under
  its title, composer, performers and recording. Composers and compositions get
  pages of their own on servers that offer them, such as Fonoteca.
- **Everything the server knows.** Artist biographies, similar artists and top
  tracks, album notes, and a page per track with its details.
- **Playlists.** Create, rename, delete and fill them. Pick several albums or
  tracks, with a right-click or a Shift-click for a range, and add them in one go.
- **Favourites.** A heart on every track, composition and folder stars it on the server.
- **Library scans.** Start a scan of the server's libraries from the settings
  page and follow its progress.
- **Moving covers.** On Fonoteca, albums with an animated cover play it on the
  album page.
- **Light and dark**, following the system, and a layout that works on a phone
  as well as on a wide screen.
- **Private.** Sign in with an API key or a username and password. Credentials
  live only in the system's secret store: the Keychain on macOS, the Secret
  Service on Linux, and on Android the app's own storage, encrypted with a key
  in the Android Keystore. No telemetry, no accounts, no ads.

## Install

### Android

<a href="https://apps.obtainium.imranr.dev/redirect?r=obtainium://app/%7B%22id%22%3A%22io.github.schotman_development.fonoteca.dev%22%2C%22url%22%3A%22https%3A%2F%2Fgithub.com%2Fschotman-development%2Ffonoteca-client%22%2C%22author%22%3A%22schotman-development%22%2C%22name%22%3A%22Fonoteca%20Dev%22%2C%22additionalSettings%22%3A%22%7B%5C%22includePrereleases%5C%22%3Atrue%2C%5C%22releaseTitleAsVersion%5C%22%3Atrue%7D%22%7D"><img src="docs/get-it-on-obtainium.png" height="54" alt="Get it on Obtainium"></a>

Every push to `main` builds a new APK into the
[edge pre-release](https://github.com/schotman-development/fonoteca-client/releases/tag/edge).
[Obtainium](https://github.com/ImranR98/Obtainium) keeps it up to date: the
button above adds the app with pre-releases on and the release title as its
version. You can also download the APK from the release page.

Edge builds install as **Fonoteca Dev**, beside a later stable release. They
run on Android 9 or newer, on 64-bit ARM, and need no Google Play Services.
Check the signing certificate's SHA-256 fingerprint before the first install,
for example with `apksigner verify --print-certs` or in Obtainium:

```
89:63:60:B9:D3:4D:2B:0D:14:B6:02:3D:4B:4E:B5:2F:D3:74:16:33:8C:27:66:AF:C9:D7:93:BB:F0:DA:57:03
```

### NixOS

Every push to `main` puts a built package, `fonoteca-nix.tar.gz`, in the
[edge pre-release](https://github.com/schotman-development/fonoteca-client/releases/tag/edge),
for x86_64 only. It needs no flakes, and nothing is compiled on your machine.
In `configuration.nix`:

```nix
environment.systemPackages = [
  (pkgs.callPackage (builtins.fetchTarball
    "https://github.com/schotman-development/fonoteca-client/releases/download/edge/fonoteca-nix.tar.gz") { })
];
```

The tarball holds the app and the FFmpeg it links. Everything else comes from
cache.nixos.org, from the nixpkgs the build was made with rather than yours, so
the first install, and a build that moves to a newer nixpkgs, downloads that
nixpkgs and libraries your system may already have in other versions. Where
your nixpkgs has a newer C or C++ library, the app uses that, so your graphics
driver loads into it.

To update, rebuild:

```sh
sudo nixos-rebuild switch --option tarball-ttl 0
```

- There is no hash on the URL, so each rebuild takes whatever build is there.
  Nix reuses its download for an hour
  ([`tarball-ttl`](https://nix.dev/manual/nix/latest/command-ref/conf-file.html#conf-tarball-ttl));
  `--option tarball-ttl 0` asks the server again at once.
- Once that hour is over, a rebuild needs the download: offline, or while the
  release has no `fonoteca-nix.tar.gz` (for the moment it is being replaced, or
  after a failed Nix build), the whole rebuild fails. Take the lines out to
  rebuild without it.
- Only the latest build exists. Older ones stay usable as long as a system
  generation holds them; after `nix-collect-garbage` has deleted one, it cannot
  be fetched again.

### Linux and macOS

To build from source with Rust (see [Development](#development)):

```sh
cargo run --release
```

With Nix, `nix run github:schotman-development/fonoteca-client` builds and
starts it on Linux.

The app starts the new interface. For one release more, `fonoteca-client
--classic` starts the previous one, in case something of it is missed.

On Linux, saving the sign-in needs a Secret Service, such as GNOME Keyring,
KWallet or KeePassXC. Without one, you sign in again on every start, and a
ListenBrainz token is used until you quit. See
[Linux secret store](#linux-secret-store).

On Linux the app needs the PipeWire (0.3.53 or later), ALSA, FFmpeg and
fontconfig libraries to start (`libpipewire-0.3-0` and `libasound2` among
them, on Debian and Ubuntu), though not PipeWire itself running. Where it runs, the app lists
every output PipeWire has, Bluetooth included, beside ALSA's direct ones to
the hardware; elsewhere, ALSA's outputs.

### Linux secret store

The app keeps the sign-in and the ListenBrainz token only in a Secret Service,
never in a file. A system that runs none, as a bare window manager does, says
so at the first step ("Nothing on this computer keeps secrets"): the app works,
but asks for the sign-in on every start, and a ListenBrainz token is kept in
memory until you quit.

To have one, run GNOME Keyring, KWallet's Secret Service or KeePassXC.

On NixOS, with GNOME Keyring:

```nix
services.gnome.gnome-keyring.enable = true;
# Optional: a window to manage the keyring's passwords.
programs.seahorse.enable = true;
```

That also unlocks the keyring at a text login (`login`). For another login
manager, turn on its PAM service as well, for example
`security.pam.services.greetd.enableGnomeKeyring = true;` or
`security.pam.services.sddm.enableGnomeKeyring = true;`. Then rebuild, and log
in again so the keyring unlocks with your password; its D-Bus service starts
when the app asks for it.

With KeePassXC instead, turn on Tools, Settings, Secret Service Integration,
and under Database, Database Settings, Secret Service Integration, expose a
group of the database, which has to be unlocked. Run only one Secret Service at
a time.

### Chromecast and other Cast devices

The sound device menu lists the Cast devices on your network (a Chromecast, or
a speaker with Chromecast built in) beside the sound devices, with their own
icon, while the menu is in use or one is played to. The app fetches each track
itself and serves it to the device from a small web server on your own
network, under an address only the device is told; the device never gets the
music server's address or your sign-in. Play, pause, seek, next and previous
reach the device. What the audio engine does does not: sound processing,
volume leveling, bit-perfect output and the app's own transcoding do not apply,
and tracks do not play gaplessly. The volume is the Cast device's own, and
radio plays on this device. If the Cast device goes away, playback pauses and
tells you. On Android the app needs no permission for this yet: Android asks for
local network access only from apps that target Android 17, and this one will
ask when it does.

### AirPlay receivers

The same menu lists AirPlay receivers, with the AirPlay icon. The app plays
to the first generation of AirPlay (RAOP). A receiver is listed when it
accepts unencrypted audio (its `et` includes 0), takes Apple Lossless at
44.1 kHz, 16-bit, stereo over UDP, and has no password. That covers:

- shairport-sync and other open-source receivers (an AirPlay 2 receiver that
  still takes the first generation counts),
- third-party speakers and receivers with AirPlay 1 that take unencrypted
  audio,
- an AirPort Express or an Apple TV (3rd generation) that advertises
  unencrypted audio as well as the RSA key, as AirPort Express models
  commonly do. None has been tried, so whether one plays is not known yet.

These are not listed, because they ask for what the app does not do yet:

- a receiver that only accepts the RSA-encrypted stream (`et` 1 without 0; a
  later step),
- a receiver with a password,
- a HomePod, an Apple TV (4th generation and later) and speakers that only
  speak AirPlay 2, which pair with the sender first.

An AirPlay receiver cannot be told to fetch a file, so the app decodes each
track and sends it, uncompressed, over the network in real time; the sound
processing, volume leveling, bit-perfect output and gapless playback do not
apply, as for Cast. Play, pause, seek, next and previous reach the receiver.
Each session starts at a fixed, moderate volume, and the receiver's own volume
control changes it from there. The sound reaches the receiver about two
seconds before it is heard, as AirPlay does, so a pause or a seek takes that
long to show in the app's position. If the receiver goes away, playback
pauses and tells you. This is checked against a stand-in receiver and
shairport-sync, not yet against Apple's own hardware.

## Servers

Any server that speaks the [OpenSubsonic API](https://opensubsonic.netlify.app)
or the older Subsonic API. The app is tested against
[Fonoteca](https://github.com/schotman-development/fonoteca) and
[Navidrome](https://www.navidrome.org). On Android, the server's address must
use https.

The app asks the server which OpenSubsonic extensions it supports and uses
those it knows. On Fonoteca, that adds composers, compositions and moving
covers.

## Development

Install Rust with [rustup](https://rustup.rs); `rust-toolchain.toml` picks the
toolchain. On Linux, Slint also needs `pkg-config` and fontconfig's development
files (`libfontconfig-dev` on Debian and Ubuntu), and playback needs FFmpeg (built
and tested with 7.1), PipeWire, ALSA and clang (`libavcodec-dev libavformat-dev
libavfilter-dev libavutil-dev libswresample-dev libpipewire-0.3-dev libasound2-dev
libclang-dev`).

```sh
cargo run
cargo test
cargo clippy --all-targets
```

The previous interface also runs in a browser (the new one is not built for it
yet). This builds it with [Trunk](https://trunkrs.dev)
in a container and serves it on http://localhost:8090, rebuilding and reloading
the page on every change:

```sh
podman compose up -d
```

A browser has no secret store, so the browser build keeps the sign-in
unencrypted in the page's localStorage until you sign out. Use it with a test
account.

The browser build shows the player, the queue and now playing as the app does,
but plays nothing: it fetches no audio, tells neither the server nor
ListenBrainz of any play, and leaves the queue saved on the server as it is.

The same command serves the component workbench on http://localhost:8091. It
shows each shared part of the UI on its own, with sample data and switches for
long text, missing artwork and light or dark mode. It also runs natively:

```sh
cargo run --bin workbench
```

The repository holds these crates:

| Crate | What it is |
| --- | --- |
| [`fonoteca-client`](crates/fonoteca-client) | The app: Slint UI in `ui/`, Rust in `src/` |
| [`opensubsonic`](crates/opensubsonic) | An async client for the OpenSubsonic API, checked against the spec's own examples |
| [`listenbrainz`](crates/listenbrainz) | A client for ListenBrainz: it checks a user token and reads back the user's top albums, artists and genres |
| [`playback`](crates/playback) | The audio player: FFmpeg decodes, the sound device plays each track in its own format where it can |
| [`network-output`](crates/network-output) | Finds devices on the network (Cast and AirPlay 1), plays a file or decoded audio to one, and serves the file to Cast devices |

The Android app is built by [`.github/workflows/rolling-release.yml`](.github/workflows/rolling-release.yml)
and packaged by Gradle in [`android/`](android).

## Roadmap

- **Playback.**
- **The whole OpenSubsonic API** and every extension the server announces, not
  only the Subsonic subset most players stop at.
- **Packages:** an AppImage for Linux, an unsigned app for macOS, and stable
  Android releases.

## Contributing

Bug reports, ideas and pull requests are welcome. See
[CONTRIBUTING.md](CONTRIBUTING.md) for how to build, test and send a change,
and [SECURITY.md](SECURITY.md) for reporting a vulnerability privately.

## License

The code is [MIT](LICENSE) licensed.

<a href="https://slint.dev"><img alt="Made with Slint" src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png" height="60"></a>

Slint is used under the
[Slint Royalty-free Desktop, Mobile, and Web Applications License](https://github.com/slint-ui/slint/blob/master/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md),
which asks for the badge above. The JSON examples in
`crates/opensubsonic/spec-examples` come from the
[OpenSubsonic API docs](https://github.com/opensubsonic/open-subsonic-api) and
keep their [Apache-2.0](crates/opensubsonic/spec-examples/LICENSE) license. The
Obtainium badge comes from [Obtainium](https://github.com/ImranR98/Obtainium).
The headphone EQ presets in `crates/fonoteca-client/data` are an extract of
[OPRA](https://github.com/opra-project/OPRA), by Roon Labs and its community.
OPRA's data is licensed
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/legalcode.en),
and the extract stays under it (see
[OPRA-LICENSE.md](crates/fonoteca-client/data/OPRA-LICENSE.md)). The app credits
OPRA, with its logo, where the presets are browsed, and each preset's creator beside it.
The browser build carries Noto Sans JP, Noto Sans KR, Noto Sans Arabic and Noto
Emoji in `crates/fonoteca-client/data/fonts`, for text its one font, Inter,
lacks. They are licensed under the SIL Open Font License 1.1 (see
[LICENSE.md](crates/fonoteca-client/data/fonts/LICENSE.md), with their sources
and versions).
