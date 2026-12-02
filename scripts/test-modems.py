#!/usr/bin/env python3
"""Offline DSP round trips, no audio device and no radio access."""
from pathlib import Path
import subprocess, sys, json
root = Path(__file__).resolve().parents[1]
engine = root / '.runtime/bin'
out = root / '.runtime/modem-tests'
out.mkdir(parents=True, exist_ok=True)
message = out / 'packet.txt'
message.write_text('N0CALL>APRS:MacPacket offline modem validation\n')
results=[]
for speed,rate in [(300,48000),(1200,48000),(2400,48000),(4800,48000),(9600,48000),(19200,96000),(38400,192000)]:
    wav=out/f'{speed}.wav'
    common=['-B',str(speed)]
    if speed==2400: common+=['-J']
    generated=subprocess.run([str(engine/'gen_packets'),*common,'-r',str(rate),'-o',str(wav),str(message)],capture_output=True,text=True)
    decoded=subprocess.run([str(engine/'atest'),*common,'-L','1',str(wav)],capture_output=True,text=True)
    ok=generated.returncode==0 and decoded.returncode==0 and 'MacPacket offline modem validation' in decoded.stdout
    (out/f'{speed}.log').write_text(generated.stdout+generated.stderr+decoded.stdout+decoded.stderr)
    results.append(dict(bps=speed,sample_rate=rate,passed=ok))
    print(f'{speed:5} bps at {rate:6} Hz: {"PASS" if ok else "FAIL"}')
(out/'results.json').write_text(json.dumps(results,indent=2)+'\n')
sys.exit(0 if all(r['passed'] for r in results) else 1)
