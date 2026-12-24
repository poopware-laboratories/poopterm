#!/bin/sh
# Runs scripts/pgo.py, which does the work, with whichever Python 3 there is:
# FreeBSD's packages install python3.11 without a python3. On Windows, run
# `python scripts/pgo.py` itself.
set -eu
scripts=$(cd "$(dirname "$0")" && pwd)
for python in python3 python3.15 python3.14 python3.13 python3.12 python3.11 python3.10; do
	if command -v "$python" >/dev/null 2>&1; then
		exec "$python" "$scripts/pgo.py" "$@"
	fi
done
echo "pgo.sh: needs Python 3.10 or newer" >&2
exit 1
