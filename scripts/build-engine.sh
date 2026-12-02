#!/bin/sh
# Build the separately licensed DSP backend; keep its exact source for redistribution.
set -eu
cd "$(dirname "$0")/.."
mkdir -p .runtime/bin .runtime/source
archive=.runtime/source/direwolf-1.8.tar.gz
if [ ! -f "$archive" ]; then
  curl --fail --location https://codeload.github.com/wb2osz/direwolf/tar.gz/refs/tags/1.8 -o "$archive"
fi
printf '%s  %s\n' 20af50f397ce492a1e42889a1e2eba54581334c0754adae8e196433998a44e3a "$archive" | shasum -a 256 -c -
if [ ! -d .runtime/source/direwolf-1.8 ]; then tar -xzf "$archive" -C .runtime/source; fi
python3 - <<'PY'
from pathlib import Path
p=Path('.runtime/source/direwolf-1.8/src/kissnet.c')
s=p.read_text()
old='sockaddr.sin_addr.s_addr = INADDR_ANY;'
new='sockaddr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);'
if old in s:
    s=s.replace(old,new)
    p.write_text(s)
assert new in s, 'Expected Dire Wolf 1.8 IPv4 bind code missing'
PY
cmake -S .runtime/source/direwolf-1.8 -B .runtime/engine-build -DCMAKE_BUILD_TYPE=Release -DCMAKE_POLICY_VERSION_MINIMUM=3.10 -DCMAKE_PREFIX_PATH=/opt/homebrew -DCMAKE_INSTALL_PREFIX="$PWD/.runtime" -DOPTIONAL_DNSSD=OFF
cmake --build .runtime/engine-build --parallel 4
cp .runtime/engine-build/src/direwolf .runtime/engine-build/src/gen_packets .runtime/engine-build/src/atest .runtime/bin/
mkdir -p .runtime/bin/data
cp .runtime/source/direwolf-1.8/data/symbols-new.txt .runtime/source/direwolf-1.8/data/tocalls.yaml .runtime/bin/data/
cp .runtime/source/direwolf-1.8/LICENSE .runtime/bin/DIREWOLF-LICENSE
printf '\nBackend ready: %s/.runtime/bin/direwolf\n' "$PWD"
