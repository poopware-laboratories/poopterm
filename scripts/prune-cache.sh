#!/bin/sh
# Leaves only the dependencies' builds in target/ before CI saves it as a
# cache: Poopterm itself is rebuilt every run. actions/cache cannot do this,
# as its exclusions apply to the paths it lists, not to what is inside them.
# For CI's own checkouts: `cargo clean -p poopterm` is the local equivalent.
#
#   scripts/prune-cache.sh
set -eu
for directory in target/*/; do
	case $directory in
	# Not in the cache: PGO's builds, and the iOS ports, which later steps
	# still read.
	'target/*/' | target/pgo/ | target/ios*/) continue ;;
	esac
	find "$directory" \( -name '*poopterm*' -o -name incremental \) -prune -exec rm -rf {} +
done
