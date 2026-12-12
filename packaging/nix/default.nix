# Installs the app CI built for the edge release, from the folder the release's
# fonoteca-nix.tar.gz unpacks to. Nothing is compiled: the app and the FFmpeg
# it links, which cache.nixos.org doesn't have, are in the folder, and every
# other library comes from the nixpkgs they were built with, so each is the one
# the app was linked against whatever nixpkgs the system is on.
#
# `pkgs.callPackage` fills in `stdenv`, the system's own.
{
  stdenv ? null,
}:

let
  build = builtins.fromJSON (builtins.readFile ./build.json);
  pkgs =
    import
      (builtins.fetchTarball {
        url = "https://github.com/NixOS/nixpkgs/archive/${build.nixpkgs.rev}.tar.gz";
        sha256 = build.nixpkgs.narHash;
      })
      {
        system = if stdenv == null then builtins.currentSystem else stdenv.hostPlatform.system;
        config = { };
        overlays = [ ];
      };
  inherit (pkgs) lib;
  # Only evaluated, for the libraries it names; its source is never needed.
  source = pkgs.callPackage ./package.nix { source = null; };

  # The system's graphics driver is loaded into the app, and needs a C and a
  # C++ library at least as new as the ones it was built with.
  newer = a: b: if lib.versionOlder a.version b.version then b else a;
  libc = if stdenv == null then pkgs.stdenv.cc.libc else newer pkgs.stdenv.cc.libc stdenv.cc.libc;
  gcc = if stdenv == null then pkgs.stdenv.cc.cc else newer pkgs.stdenv.cc.cc stdenv.cc.cc;
  loader = "${libc}/lib/ld-linux-x86-64.so.2";

  libraries = [
    libc
    gcc.lib
  ]
  ++ source.libraries
  ++ map (input: input.lib or input.out) source.ffmpeg.buildInputs;
in
assert lib.assertMsg (
  pkgs.stdenv.hostPlatform.system == "x86_64-linux"
) "Fonoteca's prebuilt package is for x86_64-linux only";
pkgs.runCommand "fonoteca-client-${build.version}"
  {
    nativeBuildInputs = [ pkgs.patchelf ];
    meta = source.meta // {
      platforms = [ "x86_64-linux" ];
      license = [
        lib.licenses.mit
        lib.licenses.lgpl21Plus # FFmpeg
      ];
      sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    };
  }
  ''
    mkdir $out
    cp -r ${./bin} $out/bin
    cp -r ${./lib} $out/lib
    cp -r ${./share} $out/share
    chmod -R u+w $out

    rpath=$out/lib:${lib.makeLibraryPath libraries}
    find $out/lib -type f -exec patchelf --set-rpath $rpath {} +
    # The C++ library is named by the app itself so that it is the one picked
    # above, not the one a library the app links would load first.
    patchelf --set-interpreter ${loader} --set-rpath $rpath --add-needed libstdc++.so.6 \
      $out/bin/fonoteca-client

    ${loader} --list $out/bin/fonoteca-client > loaded
    if grep "not found" loaded; then exit 1; fi
  ''
