#!/usr/bin/env python3
"""Print docs-only or not-docs-only for two GitHub push commit SHAs.

Run in the checkout, passing the push event's before and after values in order.
An unusable comparison prints not-docs-only so the normal release path runs.
"""
import argparse
import os
import re
import subprocess

# No Markdown file is a build or test input of this crate today. List one here if it becomes one
# (for example through include_str!).
DOC_INPUTS = set()
LEGAL_NAME = re.compile(rb'licen[cs]e|licen[cs]ing|notice|copying|copyright', re.IGNORECASE)
PUSH_SHA = re.compile(r'[0-9a-fA-F]{40}')
# Only additions, modifications and deletions of non-executable regular files.
DOC_CHANGES = {(b':000000', b'100644', b'A'), (b':100644', b'100644', b'M'),
               (b':100644', b'000000', b'D')}


def is_docs_path(path):
    if path == b'README.md':
        return True
    return (path.startswith(b'docs/') and path.endswith(b'.md') and path not in DOC_INPUTS
            and not LEGAL_NAME.search(path)
            and all(part and not part.startswith(b'.') for part in path.split(b'/')))


def is_docs_only(before, after):
    if not all(PUSH_SHA.fullmatch(sha) and sha != '0' * 40 for sha in (before, after)):
        return False

    # Check the exact objects (a tag or tree is not a push commit) and don't
    # let replace refs or a partial clone change the meaning of the endpoints.
    env = dict(os.environ, GIT_NO_LAZY_FETCH='1')

    def git(*args, input=None):
        return subprocess.run(['git', '--no-replace-objects', *args], input=input,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=True, env=env).stdout

    try:
        if git('cat-file', '--batch-check=%(objecttype)',
               input=f'{before}\n{after}\n'.encode('ascii')) != b'commit\ncommit\n':
            return False
        # Compare the pushed endpoint trees, not HEAD^ or a merge base. Turning
        # off rename detection exposes both the old and new paths independently.
        # Raw records also expose both modes: a path alone cannot distinguish a
        # Markdown edit from a mode change or a symlink with a Markdown name.
        changed = git('diff', '--raw', '-z', '--no-renames', '--no-relative',
                      '--ignore-submodules=none', '--no-ext-diff', before, after, '--')
    except (OSError, subprocess.CalledProcessError):
        return False

    if not changed.endswith(b'\0'):
        return False
    records = changed[:-1].split(b'\0')
    if len(records) % 2:
        return False
    for header, path in zip(records[::2], records[1::2]):
        fields = header.split(b' ')
        if len(fields) != 5 or (fields[0], fields[1], fields[4]) not in DOC_CHANGES or not is_docs_path(path):
            return False
    return True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('before')
    parser.add_argument('after')
    args = parser.parse_args()
    print('docs-only' if is_docs_only(args.before, args.after) else 'not-docs-only')


if __name__ == '__main__':
    main()
