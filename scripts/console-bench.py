"""Compare identical installed libraries, then measure the corrected 5,000 fixture.

Only public BC7 cover files are copied from the existing cache. Accounts, sources,
preferences and downloads are never copied. GUI runs are strictly sequential.
"""
from pathlib import Path
import json,os,re,subprocess,time,shutil
if os.environ.get('VITRINE_FOREGROUND_TESTS')!='1':
 raise SystemExit('Este teste usa janelas em primeiro plano. Use background-smoke.py/idle-smoke.py; bancada interativa exige VITRINE_FOREGROUND_TESTS=1.')
ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/'artifacts/console-bench'/str(time.time_ns());OUT.mkdir(parents=True)
NEW=ROOT/'target/release/vitrine.exe'
OLD=Path(os.environ.get('VITRINE_BENCH_BASELINE',str(ROOT/'artifacts/releases/1.8.0/payload/vitrine.exe')))
def output(exe,args):
    return subprocess.check_output([str(exe),*args],cwd=ROOT,text=True,encoding='utf-8',creationflags=0x08000000,timeout=20)
installed=output(NEW,['--instalados'])
ids=[int(i) for i in re.findall(r'^\s+(\d+)\s+.+$',installed,re.M) if int(i)>0]
def hash_name(key):
    value=0xcbf29ce484222325
    for byte in key.encode():value=((value^byte)*0x100000001b3)&((1<<64)-1)
    return f'{value:016x}.bc7'
profiles={name:OUT/(name+'-profile') for name in ['old','new']}
cache=Path(os.environ['LOCALAPPDATA'])/'Vitrine/capas';copied=0
for appid in ids:
    name=hash_name(f'https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}/library_600x900.jpg')
    source=cache/name
    if not source.is_file():continue
    for profile in profiles.values():
        target=profile/'Vitrine/capas'/name;target.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(source,target)
    copied+=1
report={'installed_count':len(ids),'covers_copied':copied,'runs':[]}
def run(name,version,args):
    log=OUT/(name+'.log')
    with log.open('w',encoding='utf-8') as stream:
        subprocess.run([str(OLD if version=='old' else NEW),*args],cwd=ROOT,env=dict(os.environ,LOCALAPPDATA=str(profiles[version])),
            stdout=stream,stderr=subprocess.STDOUT,creationflags=0x08000000,check=True,timeout=40)
    text=log.read_text(encoding='utf-8')
    lines=[s for s in text.splitlines() if any(v in s for v in ['biblioteca de teste','biblioteca final','trabalho/quadro sem espera','intervalo entre quadros','CPU real','peso no sistema','despertares sem desenhar','quadros                     ','TOTAL ate o primeiro pixel'])]
    if '--games' in args:
        n=int(args[args.index('--games')+1]);assert f'biblioteca final: {n} títulos, {n} visíveis' in text,lines
    report['runs'].append({'name':name,'measurements':lines})
    print(json.dumps(report['runs'][-1]),flush=True)
    (OUT/'result.json').write_text(json.dumps(report,indent=2),encoding='utf-8')
# Warm atlas/shader/cover caches for each binary with the same installed data.
run('warm-old','old',['--library','--frames','2'])
run('warm-new','new',['--library','--frames','2'])
for i,version in enumerate(['old','new','new','old']):
    run(f'scroll-{i}-{version}',version,['--library','--scroll','6'])
for page,flag in [('home','--home'),('quick','--quick-menu')]:
    for version in ['old','new']:
        run(f'{page}-idle-{version}',version,[flag,'--idle','8'])
run('synthetic-5000','new',['--games','5000','--scroll','8'])
run('home-4k','new',['--home','--ui-size','3840x2160','--shot',str(OUT/'home-4k.bmp')])
run('home-720p-ps','new',['--home','--controller-icons','playstation','--ui-size','1280x720','--shot',str(OUT/'home-720p-ps.bmp')])
from PIL import Image
for name in ['home-4k','home-720p-ps']:
    im=Image.open(OUT/(name+'.bmp'));im.save(OUT/(name+'.png'));im.thumbnail((1920,1080));im.save(OUT/(name+'-preview.png'))
print(json.dumps({'output':str(OUT),'installed':len(ids),'covers':copied}),flush=True)
