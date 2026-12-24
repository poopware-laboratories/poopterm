#!/usr/bin/env bash
# Let this arm64 machine (Debian 13, Ubuntu 26.04 or newer) run 32-bit ARM programs, in
# containers too, through qemu:
#
#   scripts/qemu-arm.sh
#
# Many 64-bit ARM server CPUs, the CI runners' among them, cannot run 32-bit
# code, yet Debian's qemu packages register no interpreter for it on arm64.
# F opens the interpreter now, so containers need no copy of it.
set -euo pipefail

sudo apt-get update -q
sudo apt-get install -qy --no-install-recommends qemu-user
magic='\x7fELF\x01\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\x28\x00'
mask='\xff\xff\xff\xff\xff\xff\xff\x00\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff\xff'
echo ":poopterm-arm:M::${magic}:${mask}:/usr/bin/qemu-arm:OCF" |
	sudo tee /etc/binfmt.d/poopterm-arm.conf >/dev/null
sudo systemctl restart systemd-binfmt
cat /proc/sys/fs/binfmt_misc/poopterm-arm
