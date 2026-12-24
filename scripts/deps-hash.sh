#!/bin/sh
# Names the Rust caches in CI: a hash of the crates LOCKFILE (Cargo.lock by
# default) pins, without Poopterm's own version, which every release changes
# while the cached dependencies stay the same.
#
#   scripts/deps-hash.sh [LOCKFILE]
set -eu
sed -e '/^name = "poopterm"/{' -e 'n' -e '/^version = /d' -e '}' "${1:-Cargo.lock}" | git hash-object --stdin
