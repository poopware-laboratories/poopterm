#!/bin/sh
# Whether CI should make the full builds (PGO, and BOLT on Linux): prints
# `full=true` or `full=false`, for $GITHUB_OUTPUT. Pull requests need them
# only when they change how Poopterm is built; every other run gets them.
# Expects the merge commit CI checks out, with its first parent.
#
#   scripts/build-changed.sh
set -eu
if [ "${GITHUB_EVENT_NAME:-}" = pull_request ] && git diff --quiet HEAD^1 HEAD -- \
	.cargo .github/workflows/ci.yml Cargo.lock Cargo.toml Makefile build build.rs flake.lock flake.nix nix \
	rust-toolchain.toml scripts/build-changed.sh scripts/build.sh scripts/fetch-bolt.sh scripts/install.sh \
	scripts/llvm_tools.py scripts/package-deb-container.sh scripts/pgo.py scripts/window_training.py; then
	echo full=false
else
	echo full=true
fi
