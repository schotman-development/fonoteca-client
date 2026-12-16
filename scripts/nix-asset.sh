#!/bin/sh
# Builds target/fonoteca-nix.tar.gz, the edge release's package for NixOS, from
# the repo root in docker.io/nixos/nix with flakes turned on.
set -eu
version=${1:?usage: $0 <version>}
cd "$(dirname "$0")/.."

# One core: with four, rustc compiles the app's crate while the crate of the new UI is
# still compiling, and the runner's 16 GB run out ("rustc was terminated by a deadly signal").
nix-build packaging/nix/asset.nix --cores 1 --argstr version "$version" --out-link target/nix-asset
cp --remove-destination "$(readlink -f target/nix-asset)" target/fonoteca-nix.tar.gz
