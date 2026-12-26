# Builds and installs system-wide. `make install` makes the best build this
# system can have, the one releases ship: LTO and PGO, laid out by BOLT on
# x86-64 Linux (scripts/pgo.py). Run it as yourself; it asks for root only to
# copy files. Works with GNU and BSD make; on Windows, run
# `python scripts/pgo.py` directly.
#
#   make                 plain release build, quicker to make
#   make install         best build for this system, installed to $(PREFIX)
#   make pgo             instrument, train on the benchmark, build optimized
#   make pgo-use         run the instrumented terminal; your session trains it
#   make pgo-build       rebuild optimized from every profile so far
#   make bolt            Linux: profile the optimized build and bolt it
#   make pgo-install     the older name of make install
#   make pgo-compare     benchmark the release, PGO and BOLT builds
#   make pgo-clean       forget all profiles
#   make pgo-clean-all   forget the PGO and BOLT builds too
#   make doctor          show the LLVM tools found; changes nothing
PREFIX ?= /usr/local
DESTDIR ?=
# MiB per benchmark workload when training.
PGO_MIB ?= 8
POOPTERM_PORTABLE ?= 0
# install: native tunes for this CPU, portable runs on any. Empty is
# native on macOS and portable elsewhere; POOPTERM_PORTABLE=1 beats both.
TUNE ?=
# 1 adds the sessions saved by pgo-use to install's own training.
SESSIONS ?= 0

all:
	sh scripts/build.sh --release --locked

run: all
	./target/release/poopterm

install:
	PREFIX=$(PREFIX) POOPTERM_PORTABLE=$(POOPTERM_PORTABLE) TUNE=$(TUNE) DESTDIR=$(DESTDIR) sh scripts/pgo.sh install-check
	POOPTERM_PORTABLE=$(POOPTERM_PORTABLE) TUNE=$(TUNE) SESSIONS=$(SESSIONS) DESTDIR=$(DESTDIR) sh scripts/pgo.sh dist $(PGO_MIB)
	PREFIX=$(PREFIX) DESTDIR=$(DESTDIR) sh scripts/pgo.sh install

pgo-install: install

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
