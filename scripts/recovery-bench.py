"""Compare the same release dashboard with/without its supervisor (isolated profile)."""
from pathlib import Path
import json,os,re,subprocess,time
from PIL import Image
ROOT=Path(__file__).resolve().parents[1];BIN=ROOT/'target/release'
OUT=ROOT/'artifacts/recovery-test';OUT.mkdir(exist_ok=True,parents=True)
env=dict(os.environ,LOCALAPPDATA=str(OUT/'benchmark-profile'))
report=[]
def run(name,supervised,args):
    path=OUT/(name+'.log')
    command=[str(BIN/('vitrine_shell.exe' if supervised else 'vitrine.exe')),*(['--'] if supervised else []),*args]
    with path.open('w',encoding='utf-8') as log:
        subprocess.run(command,cwd=ROOT,env=env,stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000,check=True,timeout=45)
    text=path.read_text(encoding='utf-8')
    measurements=[line for line in text.splitlines() if any(key in line for key in ('trabalho/quadro','intervalo entre','CPU real','peso no sistema','repouso','primeiro pixel','processo','cpu/'))]
    report.append({'case':name,'supervised':supervised,'measurements':measurements})
    print(json.dumps(report[-1]),flush=True)

for size in ['3840x2160','1280x720']:
    name='settings-system-'+size
    run(name,True,['--settings','--secao','7','--games','0','--ui-size',size,'--shot',str(OUT/(name+'.bmp'))])
    im=Image.open(OUT/(name+'.bmp'));im.save(OUT/(name+'.png'));im.thumbnail((1920,1080));im.save(OUT/(name+'-preview.png'))
run('idle-direct',False,['--games','547','--idle','10'])
run('idle-supervised',True,['--games','547','--idle','10'])
# ABBA reduces the effect of gradual changes in system temperature/load.
for i,supervised in enumerate([False,True,True,False]):
    run('scroll-'+str(i)+'-'+('supervised' if supervised else 'direct'),supervised,['--games','5000','--scroll','8'])
(OUT/'benchmark.json').write_text(json.dumps(report,indent=2),encoding='utf-8')
