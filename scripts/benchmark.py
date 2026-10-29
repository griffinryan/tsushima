#!/usr/bin/env python3
"""Sequential uncaptured benchmarks with provenance and a strict 60 fps gate."""
import argparse
import hashlib
import itertools
import json
import os
from pathlib import Path
import platform
import subprocess
import csv
import math

ROOT = Path(__file__).resolve().parents[1]

def percentile(values, q):
    return sorted(values)[min(len(values)-1, math.ceil(len(values)*q)-1)]

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--output', type=Path, required=True)
    p.add_argument('--suite', choices=['quick', 'acceptance', 'isolate'], default='quick')
    p.add_argument('--skip', help='Diagnostic comma-separated subsystem isolation')
    p.add_argument('--case', help='Only run cases whose name contains this text')
    p.add_argument('--repeats', type=int, default=3)
    p.add_argument('--profile-gpu', action='store_true')
    p.add_argument('--no-build', action='store_true')
    p.add_argument('--lighting-profile', type=Path)
    p.add_argument('--lighting-panel', action='store_true')
    a = p.parse_args()
    if a.repeats < 1: p.error('repeats must be positive')
    out = a.output.resolve()
    out.mkdir(parents=True, exist_ok=False)
    def run(cmd, **kw):
        return subprocess.run(cmd, cwd=ROOT, check=True, **kw)
    if not a.no_build: run(['cargo', 'build', '--release', '--offline'])
    binary = ROOT/'target/release/tsushima'
    metadata = dict(platform=platform.platform(), backend=os.getenv('WGPU_BACKEND', 'default'),
                    revision=run(['git','rev-parse','HEAD'], capture_output=True,text=True).stdout.strip(),
                    binary_sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),
                    sources={str(f.relative_to(ROOT)):hashlib.sha256(f.read_bytes()).hexdigest()
                             for folder in ['src','assets/shaders'] for f in sorted((ROOT/folder).glob('*')) if f.is_file()},
                    suite=a.suite, repeats=a.repeats, profile_gpu=a.profile_gpu, skip=a.skip, case=a.case, resolution=[1920,1080])
    if a.lighting_profile:
        a.lighting_profile = a.lighting_profile.resolve()
        profile_bytes = a.lighting_profile.read_bytes()
        (out/'lighting-profile.json').write_bytes(profile_bytes)
        metadata['lighting_profile_sha256'] = hashlib.sha256(profile_bytes).hexdigest()
    metadata['lighting_panel'] = a.lighting_panel
    (out/'metadata.json').write_text(json.dumps(metadata, indent=2))
    (out/'source.diff').write_text(run(['git','diff'],capture_output=True,text=True).stdout)
    cases=[]
    views=['meadow','grove','vista','woodland'] if a.suite=='acceptance' else ['meadow','woodland']
    times=[6.5,12,17,0] if a.suite=='acceptance' else [16]
    weathers=['clear','cloudy','foggy','rain'] if a.suite=='acceptance' else ['clear']
    for view,hour,weather in itertools.product(views,times,weathers):
        cases.append((f'{view}-{hour}-{weather}',20,['--benchmark-stationary','--view',view,'--time-of-day',str(hour),'--time-hold','--weather',weather,'--weather-hold']))
    cases.append(('traversal',60,['--time-of-day','16','--time-hold','--weather','clear','--weather-hold']))
    if a.suite=='acceptance':
        cases += [('woodland-path',60,['--benchmark-path','--view','woodland','--time-of-day','16','--time-hold','--weather-hold']),
                  ('day-night',60,['--benchmark-stationary','--view','woodland','--day-length','60','--weather-hold'])]
        for source,target in [('clear','rain'),('rain','clear')]:
            cases.append((f'{source}-to-{target}',60,['--benchmark-stationary','--view','woodland','--time-hold','--weather',source,'--weather-transition-to',target]))
    if a.suite=='isolate':
        base=['--benchmark-stationary','--view','woodland','--time-of-day','16','--time-hold','--weather','clear','--weather-hold']
        cases=[('full',15,base)]+[(f'without-{name}',15,base+['--benchmark-skip',name]) for name in ['haze','look','probes','clouds','environment','shadows','contact','grass','trees','terrain']]
    if a.case: cases=[c for c in cases if a.case in c[0]]
    if not cases: p.error("no matching cases")
    results=[]
    for name,duration,flags in cases:
        for repeat in range(a.repeats):
            key=f'{name}-{repeat+1}'
            command=[str(binary),'--benchmark','--duration',str(duration),'--benchmark-output',str(out/f'{key}.csv'),*flags]
            if a.lighting_profile: command += ['--lighting-profile', str(a.lighting_profile)]
            if a.lighting_panel: command += ['--lighting-panel']
            if a.profile_gpu: command+=['--profile-gpu']
            if a.skip: command+=['--benchmark-skip',a.skip]
            with (out/f'{key}.log').open('w') as log:
                run(command,stdout=log,stderr=subprocess.STDOUT,timeout=duration+240)
            if not (out/f'{key}.csv').exists():
                results.append({'case': key, 'pass': False, 'error': 'Renderer exited before measurement; inspect log', 'command': command})
                (out/'results.json').write_text(json.dumps(results,indent=2))
                print(f'{key}: no measured frames; inspect {out}/{key}.log', flush=True)
                return 1
            with (out/f'{key}.csv').open() as f: rows=list(csv.DictReader(f))
            values=[float(r['frame_ms']) for r in rows]
            assert values, f'No measured frames: {key}'
            result=dict(case=key,command=command,samples=len(values),median_ms=percentile(values,.5),p95_ms=percentile(values,.95),p99_ms=percentile(values,.99),max_ms=max(values),over_16_67=sum(v>1000/60 for v in values),over_33_33=sum(v>1000/30 for v in values),over_50=sum(v>50 for v in values))
            result['phases']={}
            for phase in sorted(set(r.get('phase','0') for r in rows)):
                phase_values=[float(r['frame_ms']) for r in rows if r.get('phase','0')==phase]
                result['phases'][['initial','transition','settled'][int(phase)]]=dict(samples=len(phase_values),p95_ms=percentile(phase_values,.95))
            result['pass']=result['p95_ms']<=1000/60 and all(p['p95_ms']<=1000/60 for p in result['phases'].values()) and not a.profile_gpu and a.suite!='isolate' and not a.skip
            results.append(result)
            (out/'results.json').write_text(json.dumps(results,indent=2))
            print(f"{key}: median {result['median_ms']:.2f}, p95 {result['p95_ms']:.2f}, p99 {result['p99_ms']:.2f} ms",flush=True)
    return 0 if all(r['pass'] for r in results) else 1

if __name__=='__main__':
    raise SystemExit(main())
