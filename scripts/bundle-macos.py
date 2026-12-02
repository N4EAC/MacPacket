#!/usr/bin/env python3
"""Bundle the UI, backend, rigctld and non-system dylibs. Run cargo build first."""
from pathlib import Path
import os, plistlib, re, shutil, subprocess, sys
root=Path(__file__).resolve().parents[1]
profile='debug' if '--debug' in sys.argv else 'release'
app=root/'dist/MacPacket.app'
if app.exists():shutil.rmtree(app)
contents=app/'Contents'
macos=contents/'MacOS'; resources=contents/'Resources'; frameworks=contents/'Frameworks'
for p in (macos,resources,frameworks):p.mkdir(parents=True,exist_ok=True)
shutil.copy2(root/f'target/{profile}/macpacket',macos/'MacPacket')
shutil.copy2(root/'.runtime/bin/direwolf',resources/'direwolf')
shutil.copy2(root/'assets/MacPacket.icns',resources/'MacPacket.icns')
shutil.copytree(root/'.runtime/source/direwolf-1.8/data',resources/'data')
rig=shutil.which('rigctld')
if not rig:raise SystemExit('Hamlib rigctld is required to build the app bundle')
shutil.copy2(rig,resources/'rigctld')
info=dict(CFBundleName='Mac Packet',CFBundleDisplayName='Mac Packet',CFBundleIdentifier='radio.macpacket.station',CFBundleVersion='12',CFBundleShortVersionString='0.2.0',CFBundleExecutable='MacPacket',CFBundleIconFile='MacPacket.icns',CFBundlePackageType='APPL',LSMinimumSystemVersion='13.0',NSHighResolutionCapable=True,NSMicrophoneUsageDescription='MacPacket monitors and decodes packet-radio audio from your selected input device.')
with (contents/'Info.plist').open('wb') as f:plistlib.dump(info,f)
# Each program/dylib refers to the bundle Frameworks directory, never Homebrew.
seen=set()
def relocate(binary):
    key=str(binary)
    if key in seen:return
    seen.add(key)
    os.chmod(binary,0o755)
    deps=subprocess.check_output(['otool','-L',str(binary)],text=True).splitlines()[1:]
    for line in deps:
        dep=line.strip().split(' (')[0]
        if not dep.startswith(('/opt/homebrew/','/usr/local/')):continue
        target=frameworks/Path(dep).name
        if not target.exists():shutil.copy2(dep,target)
        new='@executable_path/../Frameworks/'+target.name if binary.parent!=frameworks else '@loader_path/'+target.name
        subprocess.run(['install_name_tool','-change',dep,new,str(binary)],check=True,capture_output=True)
        if target!=binary:relocate(target)
    if binary.suffix=='.dylib':subprocess.run(['install_name_tool','-id','@rpath/'+binary.name,str(binary)],check=True,capture_output=True)
for binary in [macos/'MacPacket',resources/'direwolf']+([resources/'rigctld'] if rig else []):relocate(binary)
# Declare the true minimum of all locally installed binaries/dependencies.
versions=[(13,0)]
for binary in seen:
    load=subprocess.check_output(['otool','-l',binary],text=True)
    versions.extend(tuple(map(int,v.split('.'))) for v in re.findall(r'\bminos\s+([0-9.]+)',load))
info['LSMinimumSystemVersion']='.'.join(map(str,max(versions)))
with (contents/'Info.plist').open('wb') as f:plistlib.dump(info,f)
# Include licensing and backend source/build instructions with the local app.
licenses=resources/'Licenses';licenses.mkdir()
shutil.copy2(root/'LICENSE',licenses/'MacPacket-MIT.txt')
shutil.copy2(root/'.runtime/bin/DIREWOLF-LICENSE',licenses/'DireWolf-GPL2.txt')
shutil.copy2(root/'THIRD_PARTY.md',licenses/'THIRD_PARTY.md')
redistribution=root/'.runtime/redistribution'
if redistribution.exists():
    shutil.copytree(redistribution/'Licenses',licenses,dirs_exist_ok=True)
    shutil.copytree(redistribution/'DependencySource',resources/'DependencySource')
source=resources/'BackendSource';source.mkdir()
shutil.copy2(root/'.runtime/source/direwolf-1.8.tar.gz',source/'direwolf-1.8.tar.gz')
shutil.copy2(root/'scripts/build-engine.sh',source/'build-engine.sh')
for path in frameworks.iterdir():subprocess.run(['codesign','--force','--sign','-',str(path)],check=True,capture_output=True)
for binary in resources.glob('*'):
    if binary.is_file() and binary.name in ('direwolf','rigctld'):subprocess.run(['codesign','--force','--sign','-',str(binary)],check=True,capture_output=True)
subprocess.run(['codesign','--force','--deep','--sign','-',str(app)],check=True,capture_output=True)
print(app)
