#!/bin/sh
# Installs a fonoteca-nix.tar.gz as a NixOS configuration does, without flakes,
# and fails if that would build anything but the package's own unpacking, so
# no Rust and no FFmpeg. Run it in a fresh docker.io/nixos/nix, whose store has
# nothing of the build in it.
set -eu
asset=$(realpath "${1:?usage: $0 <fonoteca-nix.tar.gz>}")
fetched="builtins.fetchTarball \"file://$asset\""

# Installs the expression and fails if Nix would build any derivation for that
# but the package's own.
check() {
  echo "== $1"
  plan=$(nix-build --dry-run -E "$2" 2>&1) || { echo "$plan"; exit 1; }
  built=$(echo "$plan" | grep '\.drv$' || true)
  echo "to be built: ${built:-nothing, installed already}"
  if echo "$built" | grep -v -e '^$' -e '/nix/store/[a-z0-9]*-fonoteca-client-[^/]*\.drv$'; then
    echo "$plan"
    echo "installing would build more than the package itself" >&2
    exit 1
  fi
  out=$(nix-build --no-out-link -E "$2")
  test -x "$out/bin/fonoteca-client"
  echo "installed $out"
}

# The two ways the C libraries are picked: the build's own, and through
# callPackage the newer of those and the system's.
check "on its own" "import ($fetched) { }"
# In a fresh store the plan is that one derivation: none means the plan was not
# read, and the checks prove nothing; two mean another build named like it.
[ "$(echo "$built" | grep -c fonoteca-client)" = 1 ] || { echo "not one package to build; is the store fresh?" >&2; exit 1; }
check "with callPackage from this system's nixpkgs" "(import <nixpkgs> { }).callPackage ($fetched) { }"
