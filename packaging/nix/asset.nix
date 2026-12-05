# The edge release's fonoteca-nix.tar.gz: the app and its FFmpeg as flake.nix
# builds them, FFmpeg's licence and what its source is, and default.nix, which
# installs them. scripts/nix-asset.sh builds it.
{ version }:

let
  flake = builtins.getFlake "path:${toString ../..}";
  pkgs = flake.inputs.nixpkgs.legacyPackages.x86_64-linux;
  inherit (pkgs) lib;
  app = flake.packages.x86_64-linux.default;
  inherit (app) ffmpeg;
  locked = (builtins.fromJSON (builtins.readFile ../../flake.lock)).nodes.nixpkgs.locked;
  build = pkgs.writeText "build.json" (
    builtins.toJSON {
      inherit version;
      nixpkgs = { inherit (locked) rev narHash; };
    }
  );
  ffmpegNotice = pkgs.writeText "ffmpeg.txt" ''
    The libraries in lib/ are FFmpeg ${ffmpeg.version} under the LGPL version 2.1 or later
    (COPYING.LGPLv2.1), as nixpkgs ${locked.rev} builds ffmpeg_7-headless without
    its GPL and version 3 parts. Their source is
    ${ffmpeg.src.gitRepoUrl or ffmpeg.src.url} at ${ffmpeg.src.rev or ffmpeg.version},
    with the patches in ffmpeg-patches/, configured with:
    ${toString ffmpeg.configureFlags}
  '';
in
pkgs.runCommand "fonoteca-nix.tar.gz" { } ''
  root=fonoteca-nix
  licenses=$root/share/licenses/fonoteca
  mkdir -p $root/bin $root/lib $licenses/ffmpeg-patches

  cp ${app}/bin/fonoteca-client $root/bin/
  cp -r ${app}/share/. $root/share/
  chmod -R u+w $root/share
  cp -d ${lib.getLib ffmpeg}/lib/*.so* $root/lib/

  cp ${../../LICENSE} $licenses/LICENSE
  cp ${ffmpeg.src}/COPYING.LGPLv2.1 $licenses/
  cp ${ffmpegNotice} $licenses/ffmpeg.txt
  ${lib.concatMapStringsSep "\n" (patch: "cp ${patch} $licenses/ffmpeg-patches/") ffmpeg.patches}

  cp ${./default.nix} $root/default.nix
  cp ${../../package.nix} $root/package.nix
  cp ${build} $root/build.json

  chmod -R u+w $root
  tar --sort=name --owner=0 --group=0 --mtime=@1 -czf $out $root
''
