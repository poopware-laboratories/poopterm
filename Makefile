# Builds and installs system-wide through scripts/install.sh; the pgo
# targets build a profile-guided optimized binary through scripts/pgo.py,
# and on Linux bolt lays it out again with llvm-bolt. Works with GNU and BSD
# make; on Windows, run `python scripts/pgo.py` directly.
#
#   make                 release build
#   make install         release build, installed to $(PREFIX)
#   make pgo             instrument, train on the benchmark, build optimized
#   make pgo-use         run the instrumented terminal; your session trains it
#   make pgo-build       rebuild optimized from every profile so far
#   make bolt            Linux: profile the optimized build and bolt it
#   make pgo-install     build what releases ship (PGO, plus BOLT on x86-64 Linux)
#                        and install it
#   make pgo-compare     benchmark the release, PGO and BOLT builds
#   make pgo-clean       forget all profiles
#   make pgo-clean-all   forget the PGO and BOLT builds too
#   make doctor          show the LLVM tools found; changes nothing
PREFIX ?= /usr/local
DESTDIR ?=
# MiB per benchmark workload when training.
PGO_MIB ?= 8
POOPTERM_PORTABLE ?= 0
# pgo-install: native tunes for this CPU, portable runs on any. Empty is
# native on macOS and portable elsewhere; POOPTERM_PORTABLE=1 beats both.
TUNE ?=
# 1 adds the sessions saved by pgo-use to pgo-install's own training.
SESSIONS ?= 0

all:
	sh scripts/build.sh --release --locked

run: all
	./target/release/poopterm

install: all
	PREFIX=$(PREFIX) DESTDIR=$(DESTDIR) sh scripts/install.sh --no-build

uninstall:
	PREFIX=$(PREFIX) DESTDIR=$(DESTDIR) sh scripts/install.sh --uninstall

pgo:
	sh scripts/pgo.sh all $(PGO_MIB)

pgo-use:
	sh scripts/pgo.sh use

pgo-build:
	sh scripts/pgo.sh build

bolt:
	sh scripts/pgo.sh bolt $(PGO_MIB)

pgo-install:
	PREFIX=$(PREFIX) DESTDIR=$(DESTDIR) sh scripts/pgo.sh install-check
	POOPTERM_PORTABLE=$(POOPTERM_PORTABLE) TUNE=$(TUNE) SESSIONS=$(SESSIONS) DESTDIR=$(DESTDIR) sh scripts/pgo.sh dist $(PGO_MIB)
	PREFIX=$(PREFIX) DESTDIR=$(DESTDIR) sh scripts/pgo.sh install

pgo-compare:
	sh scripts/pgo.sh compare

pgo-clean:
	sh scripts/pgo.sh clean

pgo-clean-all:
	sh scripts/pgo.sh clean-all

doctor:
	sh scripts/pgo.sh doctor

clean:
	cargo clean

.PHONY: all run install uninstall pgo pgo-use pgo-build bolt pgo-install pgo-compare pgo-clean pgo-clean-all doctor clean
