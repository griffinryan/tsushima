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
import re

ROOT = Path(__file__).resolve().parents[1]

def percentile(values, q):
    return sorted(values)[min(len(values)-1, math.ceil(len(values)*q)-1)]

def gates(rows, duration, transition=False):
    """Reject incomplete samples and require both steady and transition budgets."""
    values = [float(r['frame_ms']) for r in rows]
    if not values:
        return dict(complete=False, phases={}, deadline_pass=False, headroom_pass=False)
    phases = {}
    for phase in sorted(set(r['phase'] for r in rows)):
        times = [float(r['frame_ms']) for r in rows if r['phase'] == phase]
        phases[['initial', 'transition', 'settled'][int(phase)]] = dict(
            samples=len(times), p95_ms=percentile(times, .95), p99_ms=percentile(times, .99))
    complete = bool(values) and float(rows[-1]['elapsed_s']) >= duration
    if transition:
        complete = complete and set(phases) == {'initial', 'transition', 'settled'}
    valid = complete and all(math.isfinite(v) and v > 0 for v in values)
    distributions = [dict(p95_ms=percentile(values, .95), p99_ms=percentile(values, .99)), *phases.values()]
    return dict(complete=valid, phases=phases,
                deadline_pass=valid and all(d['p99_ms'] <= 1000/60 for d in distributions),
                headroom_pass=valid and all(d['p95_ms'] <= 12 and d['p99_ms'] <= 1000/60 for d in distributions))

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--output', type=Path, required=True)
    p.add_argument('--suite', choices=['quick', 'acceptance', 'isolate'], default='quick')
    p.add_argument('--quality', choices=['balanced', 'cinematic'], default='balanced')
    p.add_argument('--cloud-quality', choices=['half', 'quarter'])
    p.add_argument('--skip', help='Diagnostic comma-separated subsystem isolation')
    p.add_argument('--case', help='Only run cases whose name contains this text')
    p.add_argument('--repeats', type=int, default=3)
    p.add_argument('--profile-gpu', action='store_true')
    p.add_argument('--no-build', action='store_true')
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
                    quality=a.quality, cloud_quality=a.cloud_quality, suite=a.suite, repeats=a.repeats, profile_gpu=a.profile_gpu, skip=a.skip, case=a.case, resolution=[1920,1080])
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
    if a.suite=='quick':
        cases.append(('woodland-16-rain',20,['--benchmark-stationary','--view','woodland','--time-of-day','16','--time-hold','--weather','rain','--weather-hold']))
        for source,target in [('clear','rain'),('rain','clear')]:
            cases.append((f'{source}-to-{target}',20,['--benchmark-stationary','--view','woodland','--time-hold','--weather',source,'--weather-transition-to',target]))
    if a.suite=='isolate':
        base=['--benchmark-stationary','--view','woodland','--time-of-day','16','--time-hold','--weather','clear','--weather-hold']
        cases=[('full',15,base)]+[(f'without-{name}',15,base+['--benchmark-skip',name]) for name in ['haze','look','probes','clouds','environment','shadows','contact','grass','trees','terrain']]
    if a.case: cases=[c for c in cases if a.case in c[0]]
    if not cases: p.error("no matching cases")
    results=[]
    for name,duration,flags in cases:
        for repeat in range(a.repeats):
            key=f'{name}-{repeat+1}'
            command=[str(binary),'--quality',a.quality,'--benchmark','--duration',str(duration),'--benchmark-output',str(out/f'{key}.csv'),*flags]
            if a.cloud_quality: command+=['--cloud-quality',a.cloud_quality]
            if a.profile_gpu: command+=['--profile-gpu']
            if a.skip: command+=['--benchmark-skip',a.skip]
            with (out/f'{key}.log').open('w') as log:
                run(command,stdout=log,stderr=subprocess.STDOUT,timeout=duration+240)
            with (out/f'{key}.csv').open() as f: rows=list(csv.DictReader(f))
            values=[float(r['frame_ms']) for r in rows]
            assert values, f'No measured frames: {key}'
            result=dict(case=key,command=command,samples=len(values),median_ms=percentile(values,.5),p95_ms=percentile(values,.95),p99_ms=percentile(values,.99),max_ms=max(values),over_16_67=sum(v>1000/60 for v in values),over_33_33=sum(v>1000/30 for v in values),over_50=sum(v>50 for v in values))
            result.update(gates(rows, duration, '--weather-transition-to' in flags))
            log_text = (out/f'{key}.log').read_text()
            context = re.search(r'BENCHMARK_CONTEXT (\{.*\})', log_text)
            result['context'] = json.loads(context.group(1)) if context else None
            diagnostic = a.profile_gpu or a.suite=='isolate' or bool(a.skip)
            result['configuration_verified'] = bool(result['context']) and result['context']['resolution'] == [1920, 1080] and result['context']['quality'] == a.quality
            result['pass'] = result['headroom_pass'] and not diagnostic and result['configuration_verified']
            results.append(result)
            (out/'results.json').write_text(json.dumps(results,indent=2))
            print(f"{key}: median {result['median_ms']:.2f}, p95 {result['p95_ms']:.2f}, p99 {result['p99_ms']:.2f} ms",flush=True)
    return 0 if all(r['pass'] for r in results) else 1

if __name__=='__main__':
    raise SystemExit(main())
