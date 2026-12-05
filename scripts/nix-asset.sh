#!/bin/sh
# Builds target/fonoteca-nix.tar.gz, the edge release's package for NixOS, from
# the repo root in docker.io/nixos/nix with flakes turned on.
set -eu
version=${1:?usage: $0 <version>}
cd "$(dirname "$0")/.."

nix-build packaging/nix/asset.nix --argstr version "$version" --out-link target/nix-asset
cp --remove-destination "$(readlink -f target/nix-asset)" target/fonoteca-nix.tar.gz
