#!/usr/bin/env python3
"""Collect verified native source archives and dependency notices for distribution.

Run cargo metadata --locked --format-version 1 --filter-platform
aarch64-apple-darwin > .runtime/release-metadata.json first.
"""
from pathlib import Path
import hashlib
import json
import re
import shutil
import subprocess
import tarfile
from concurrent.futures import ThreadPoolExecutor

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / '.runtime/redistribution'
LICENSES = OUT / 'Licenses'
SOURCE = OUT / 'DependencySource'
LICENSES.mkdir(parents=True, exist_ok=True)
SOURCE.mkdir(parents=True, exist_ok=True)
native = []
for name in ('hamlib', 'portaudio', 'hidapi', 'libusb'):
    prefix = Path('/opt/homebrew/opt') / name
    formula = prefix / '.brew' / (name + '.rb')
    text = formula.read_text()
    url = re.search(r'^  url "([^"]+)"', text, re.M)[1]
    expected = re.search(r'^  sha256 "([^"]+)"', text, re.M)[1]
    archive = SOURCE / url.rsplit('/', 1)[1]
    if not archive.exists():
        subprocess.run(['curl', '--fail', '--location', '--retry', '3', url,
                        '-o', str(archive)], check=True)
    actual = hashlib.sha256(archive.read_bytes()).hexdigest()
    if actual != expected:
        raise SystemExit(f'Checksum mismatch: {archive.name}')
    shutil.copy2(formula, SOURCE / formula.name)
    dest = LICENSES / name
    dest.mkdir(exist_ok=True)
    # Read archives without extracting paths supplied by the archive.
    with tarfile.open(archive) as tf:
        for member in tf.getmembers():
            basename = Path(member.name).name
            if member.isfile() and re.match(r'^(COPYING|LICENSE|LICENCE|AUTHORS|NOTICE)([.\-_]|$)', basename, re.I):
                rel = Path(*Path(member.name).parts[1:])
                if '..' in rel.parts or rel.is_absolute():
                    continue
                target = dest / rel
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(tf.extractfile(member).read())
    native.append(dict(name=name, version=prefix.resolve().name, url=url,
                       sha256=actual, archive=archive.name))
    print(f'Collected {name} {prefix.resolve().name}', flush=True)

metadata = json.loads((ROOT / '.runtime/release-metadata.json').read_text())
resolved = {node['id'] for node in metadata['resolve']['nodes']}
crates = []
for package in metadata['packages']:
    if package['id'] not in resolved or package['source'] is None:
        continue
    directory = Path(package['manifest_path']).parent
    dest = LICENSES / 'Rust' / f"{package['name']}-{package['version']}"
    copied = []
    for path in directory.rglob('*'):
        if path.is_file() and re.match(r'^(COPYING|LICENSE|LICENCE|NOTICE|OFL|UFL)([.\-_]|$)', path.name, re.I):
            target = dest / path.relative_to(directory)
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(path, target)
            copied.append(str(path.relative_to(directory)))
    if package.get('license_file'):
        path = directory / package['license_file']
        target = dest / path.name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(path, target)
    # Include exact registry sources as well, including MPL-covered files.
    cache = directory.parent.parent.parent / 'cache' / directory.parent.name
    archive = cache / f"{directory.name}.crate"
    if not archive.exists():
        raise SystemExit(f'Missing registry source: {archive}')
    rust_source = SOURCE / 'Rust'
    rust_source.mkdir(exist_ok=True)
    shutil.copy2(archive, rust_source / archive.name)
    crates.append(dict(name=package['name'], version=package['version'],
                       license=package['license'], repository=package['repository'],
                       notices=copied))
(LICENSES / 'rust-dependencies.json').write_text(json.dumps(crates, indent=2) + '\n')
# Some workspace crates omit the repository-level license from their registry
# package. Recover those notices from the crate's recorded upstream revision.
missing = [row for row in crates if not row['notices']]
groups = {}
for row in missing:
    package = next(p for p in metadata['packages']
                   if p['name'] == row['name'] and p['version'] == row['version'])
    directory = Path(package['manifest_path']).parent
    vcs = directory / '.cargo_vcs_info.json'
    revision = json.loads(vcs.read_text())['git']['sha1'] if vcs.exists() else 'HEAD'
    repo = re.search(r'github.com/([^/]+/[^/#]+)', package['repository'])[1].removesuffix('.git')
    groups.setdefault((repo, revision), []).append(row)

def collect_upstream(item):
    (repo, revision), rows = item
    cache = ROOT / '.runtime/notice-sources'
    cache.mkdir(exist_ok=True)
    archive = cache / (repo.replace('/', '-') + '-' + revision + '.tar.gz')
    if not archive.exists():
        subprocess.run(['curl', '--silent', '--show-error', '--fail', '--location',
                        '--retry', '3', f'https://codeload.github.com/{repo}/tar.gz/{revision}',
                        '-o', str(archive)], check=True)
    notices = []
    with tarfile.open(archive) as tf:
        for member in tf.getmembers():
            parts = Path(member.name).parts[1:]
            if member.isfile() and parts and len(parts) <= 3 and re.match(
                    r'^(COPYING|LICENSE|LICENCE|NOTICE)([.\-_]|$)', parts[-1], re.I):
                if '..' not in parts:
                    notices.append((Path(*parts), tf.extractfile(member).read()))
    for row in rows:
        dest = LICENSES / 'Rust' / f"{row['name']}-{row['version']}" / 'upstream'
        if not notices:
            if row['license'] not in ('MIT', 'CC0-1.0'):
                raise RuntimeError(f'No upstream license notices found for {repo}@{revision}')
            # A few older MIT crates ship only a manifest license declaration.
            # Retain it and author metadata; do not invent a copyright notice.
            package = next(p for p in metadata['packages']
                           if p['name'] == row['name'] and p['version'] == row['version'])
            dest.mkdir(parents=True, exist_ok=True)
            shutil.copy2(package['manifest_path'], dest / 'Cargo.toml')
            declaration = (
                f"Upstream declares {row['license']} in Cargo.toml and supplies no separate license file.\n"
                + 'Upstream authors: ' + ', '.join(package['authors']) + '\n\n'
            )
            if row['license'] == 'MIT':
                mit = (ROOT / 'LICENSE').read_text().split('Permission is hereby granted', 1)[1]
                declaration += 'Permission is hereby granted' + mit
            else:
                declaration += 'https://creativecommons.org/publicdomain/zero/1.0/legalcode\n'
            (dest / 'LICENSE-declaration.txt').write_text(declaration)
        for rel, data in notices:
            target = dest / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        row['upstream_notices'] = dict(repository=repo, revision=revision,
                                       paths=[str(p) for p, _ in notices])
    print(f'Collected upstream notices: {repo}@{revision[:8]}', flush=True)

with ThreadPoolExecutor(max_workers=4) as pool:
    list(pool.map(collect_upstream, groups.items()))
(LICENSES / 'rust-dependencies.json').write_text(json.dumps(crates, indent=2) + '\n')
(SOURCE / 'native-sources.json').write_text(json.dumps(native, indent=2) + '\n')
(SOURCE / 'README.txt').write_text('''Corresponding dependency sources for Mac Packet beta

Native libraries are dynamically linked and may be replaced in Contents/Frameworks.
Native source archives are unmodified upstream releases, verified against the
SHA-256 in the accompanying installed Homebrew formula. native-sources.json
records each version, upstream URL and checksum. Formula files contain the
build/configure/install instructions used by Homebrew; install Xcode command
line tools and the formula build dependencies, then use those instructions.
Packaging only relocates dylib load paths and applies ad-hoc signatures.

Hamlib includes rigctld (GPL) and libhamlib (LGPL); see Licenses/hamlib.
libusb is LGPL; PortAudio is MIT; HIDAPI uses its BSD license alternative.
Rust/ contains exact crates.io source packages (tar.gz .crate archives),
including their license notices. Cargo.lock in the project pins these versions.
The list includes platform/build dependencies, some unused in the final binary.

Dire Wolf source and its exact loopback-listener patch/build script are in
the separate Resources/BackendSource directory. No other Dire Wolf source
changes are made. Mac Packet source and release build scripts are published at
https://github.com/N4EAC/MacPacket/tree/v0.2.0-beta.1

To rebuild the application, use the repository build instructions. Modified
libraries can be substituted, then the app re-signed using:
codesign --force --deep --sign - MacPacket.app
No signing keys or device authorization are required for this ad-hoc build.
''')
print(f'Collected notices and source for {len(crates)} resolved Rust crates')
