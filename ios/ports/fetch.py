#!/usr/bin/env python3
"""Fetches the sources of the programs ported to iOS (ios/ports/sources)
into target/ios-ports, where ios/commands/build.sh and ios/packages expect
them:

    python3 -I ios/ports/fetch.py [--cache DIR] [--out DIR]

Each archive is downloaded once into the cache, named by its SHA-256, checked
against it, and unpacked as data only (no links out of the folder, no device
files); nothing in it is run. A folder already unpacked from the same archive
is kept, so a second run downloads and unpacks nothing, and so is a folder
this script did not unpack (a clone being worked on).
"""
import argparse
import hashlib
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile

NAME = re.compile(r'[A-Za-z0-9][A-Za-z0-9._+-]*')
SHA256 = re.compile(r'[0-9a-f]{64}')
# Written in each unpacked folder: the SHA-256 of the archive it came from.
STAMP = '.poopterm-source'


def parse(text):
    """The (directory, sha256, url) of each line of a sources file."""
    sources, seen = [], set()
    for number, line in enumerate(text.splitlines(), 1):
        fields = line.split('#', 1)[0].split()
        if not fields:
            continue
        if len(fields) != 3:
            raise ValueError(f'line {number}: expected a directory, a SHA-256 and a URL')
        directory, sha256, url = fields
        if not NAME.fullmatch(directory):
            raise ValueError(f'line {number}: {directory!r} is not a plain folder name')
        if not SHA256.fullmatch(sha256):
            raise ValueError(f'line {number}: {sha256!r} is not a SHA-256 in lower-case hex')
        if not url.startswith('https://'):
            raise ValueError(f'line {number}: {url!r} is not an https URL')
        if directory in seen:
            raise ValueError(f'line {number}: {directory} is listed twice')
        seen.add(directory)
        sources.append((directory, sha256, url))
    return sources


def digest(path):
    with open(path, 'rb') as file:
        return hashlib.file_digest(file, 'sha256').hexdigest()


def curl(url, path):
    # https only, redirects included (SourceForge redirects to a mirror).
    subprocess.run(['curl', '-fsSL', '--retry', '3', '--proto', '=https', '--proto-redir',
                    '=https', '-o', str(path), url], check=True)


def download(url, sha256, cache, fetch=curl):
    """The cached archive of `url`, downloaded first unless the cache has it."""
    path = cache / sha256
    if path.is_file() and digest(path) == sha256:
        return path
    cache.mkdir(parents=True, exist_ok=True)
    partial = cache / f'{sha256}.part'
    fetch(url, partial)
    actual = digest(partial)
    if actual != sha256:
        partial.unlink()
        raise ValueError(f'{url}: SHA-256 is {actual}, expected {sha256}')
    partial.replace(path)
    return path


def unpack(archive, sha256, out, directory):
    """Unpacks `archive`'s one top-level folder as out/directory. False if
    that folder already came from this archive, or did not come from this
    script at all (a clone of someone's own, which is kept as it is)."""
    target = out / directory
    stamp = target / STAMP
    if target.exists() and not stamp.is_file():
        print(f'kept {target}: not unpacked by {Path(__file__).name}', file=sys.stderr)
        return False
    if stamp.is_file() and stamp.read_text().strip() == sha256:
        return False
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out) as temp:
        with tarfile.open(archive) as tar:
            tar.extractall(temp, filter='data')
        top = list(Path(temp).iterdir())
        if len(top) != 1 or not top[0].is_dir():
            raise ValueError(f'{directory}: the archive must hold exactly one folder')
        if target.exists():
            shutil.rmtree(target)
        top[0].rename(target)
    stamp.write_text(sha256 + '\n')
    return True


def fetch_all(sources, cache, out, fetch=curl):
    """Fetches and unpacks every source; returns the folders unpacked anew."""
    unpacked = []
    for directory, sha256, url in sources:
        if unpack(download(url, sha256, cache, fetch), sha256, out, directory):
            unpacked.append(directory)
    return unpacked


if __name__ == '__main__':
    root = Path(__file__).resolve().parents[2]
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n', 1)[0])
    parser.add_argument('--cache', type=Path, default=root / 'target/ios-ports-cache')
    parser.add_argument('--out', type=Path, default=root / 'target/ios-ports')
    args = parser.parse_args()
    sources = parse((Path(__file__).parent / 'sources').read_text())
    unpacked = fetch_all(sources, args.cache, args.out)
    print(f'{len(sources)} sources in {args.out}, {len(unpacked)} unpacked now')
