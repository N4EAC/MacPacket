#!/usr/bin/env python3
"""Compile the bundled Hamlib backend's named model catalog into the UI."""
from pathlib import Path
import re, shutil, subprocess
root=Path(__file__).resolve().parents[1]
rig=shutil.which('rigctld') or '/opt/homebrew/bin/rigctld'
text=subprocess.check_output([rig,'-l'],text=True)
models=[]
for line in text.splitlines():
    fields=re.split(r'\s{2,}',line.strip())
    if len(fields)>=5 and fields[0].isdigit():
        models.append((int(fields[0]),f'{fields[1]} {fields[2]}',fields[4]))
if not models:raise SystemExit('Hamlib returned no radio models')
version=subprocess.check_output([rig,'--version'],text=True).splitlines()[0]
out='# '+version+'\n'+''.join(f'{i}\t{name}\t{status}\n' for i,name,status in models)
(root/'assets/hamlib-models.tsv').write_text(out)
print(f'Bundled radio catalog: {len(models)} named models')
