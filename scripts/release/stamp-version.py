#!/usr/bin/env python3
"""Writes a release version into Cargo.toml and Cargo.lock, in place.

Usage: stamp-version.py VERSION [--root DIR]

The branches keep the placeholder 0.0.0. A release commit (release-tags.py) carries the real version, so the tagged
source declares the version of its tag. Cargo.toml: the `version` of [package] or [workspace.package]. Cargo.lock: the
packages of this repository (no `source`) that carry the placeholder. Nothing is written unless both change.
"""
import argparse
import re
import sys
from pathlib import Path

VERSION = re.compile(r'(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(-[0-9A-Za-z]+(\.[0-9A-Za-z]+)*)?')
PLACEHOLDER = 'version = "0.0.0"'
OWN_TABLES = ('[package]', '[workspace.package]')


def stamp_manifest(text, version):
    lines, table, count = text.split('\n'), '', 0
    for index, line in enumerate(lines):
        if line.startswith('['):
            table = line.strip()
        elif table in OWN_TABLES and line.strip() == PLACEHOLDER:
            lines[index] = f'version = "{version}"'
            count += 1
    return '\n'.join(lines), count


def stamp_lock(text, version):
    blocks, count = text.split('\n\n'), 0
    for index, block in enumerate(blocks):
        lines = block.split('\n')
        if '[[package]]' in lines and PLACEHOLDER in lines and not any(line.startswith('source =') for line in lines):
            lines[lines.index(PLACEHOLDER)] = f'version = "{version}"'
            blocks[index] = '\n'.join(lines)
            count += 1
    return '\n\n'.join(blocks), count


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('version')
    parser.add_argument('--root', default='.')
    args = parser.parse_args(argv)
    if not VERSION.fullmatch(args.version):
        print(f'not a version: {args.version!r}', file=sys.stderr)
        return 2
    results = []
    for name, stamp in (('Cargo.toml', stamp_manifest), ('Cargo.lock', stamp_lock)):
        path = Path(args.root) / name
        text, count = stamp(path.read_text(encoding='utf-8'), args.version)
        if not count:
            print(f'{name} has no {PLACEHOLDER} of this repository to stamp', file=sys.stderr)
            return 1
        results.append((path, text))
    for path, text in results:
        path.write_text(text, encoding='utf-8')
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
