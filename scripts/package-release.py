#!/usr/bin/env python3
"""Package the existing self-contained app as a beta ZIP and drag-install DMG."""
from pathlib import Path
import hashlib
import plistlib
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / 'dist'
APP = DIST / 'MacPacket.app'
TAG = 'v0.2.0-beta.1'
STEM = f'MacPacket-{TAG}-macOS-arm64'
info = plistlib.loads((APP / 'Contents/Info.plist').read_bytes())
resources = APP / 'Contents/Resources'
for item in ('direwolf', 'rigctld', 'Licenses/rust-dependencies.json',
             'DependencySource/native-sources.json', 'BackendSource/direwolf-1.8.tar.gz'):
    if not (resources / item).exists():
        raise SystemExit(f'Missing required release component: {item}')
subprocess.run(['codesign', '--verify', '--deep', '--strict', str(APP)], check=True)
subprocess.run(['ditto', '-c', '-k', '--sequesterRsrc', '--keepParent',
                str(APP), str(DIST / (STEM + '.zip'))], check=True)
stage = ROOT / '.runtime/release-dmg'
if stage.exists():
    shutil.rmtree(stage)
stage.mkdir()
shutil.copytree(APP, stage / APP.name, symlinks=True)
(stage / 'Applications').symlink_to('/Applications')
(stage / 'Read Me.txt').write_text(f'''Mac Packet {TAG} — BETA
Created by Eduardo (N4EAC)

Requires Apple Silicon (arm64), macOS {info['LSMinimumSystemVersion']} or later.
Drag MacPacket.app to Applications, then eject this disk image.
Dire Wolf, Hamlib rigctld and their runtime libraries are included.
No Homebrew or Rust installation is required to run the app.

This beta is ad-hoc signed, not Apple notarized. macOS may block first launch;
use System Settings > Privacy & Security > Open Anyway if you trust the download.
Allow microphone access when requested for receiving/monitoring audio.

In MacWinlink choose Packet / KISS over TCP, host 127.0.0.1, port 8001,
radio port 0. Select the matching RF waveform/rate in Mac Packet before Start.
For DigiRig, select its USB audio input/output and serial RTS PTT device;
Hamlib is optional when no CAT control is needed.
Start enables TX unless Inhibit TX is checked.

Beta limitations: no verified over-air MacWinlink-to-RMS session; 19200/38400
bps are experimental and need a compatible wideband baseband path.

Source, setup, credits, and issue reports:
https://github.com/N4EAC/MacPacket

Third-party licenses and corresponding source archives are inside the app:
Contents/Resources/Licenses, DependencySource, and BackendSource.
''')
dmg = DIST / (STEM + '.dmg')
subprocess.run(['hdiutil', 'create', '-volname', 'Mac Packet Beta',
                '-srcfolder', str(stage), '-format', 'UDZO', '-ov', str(dmg)], check=True)
subprocess.run(['hdiutil', 'verify', str(dmg)], check=True)
assets = [DIST / (STEM + ext) for ext in ('.zip', '.dmg')]
(DIST / 'SHA256SUMS.txt').write_text(''.join(
    f'{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}\n' for path in assets))
for path in assets:
    print(f'{path.name}: {path.stat().st_size:,} bytes')
