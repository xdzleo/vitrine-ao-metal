"""Capture real DX12 screens and measure production idle/scroll, with an isolated profile."""
from pathlib import Path
import importlib.util, subprocess, os, json
from PIL import Image
ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('fixture',ROOT/'scripts/bridge-smoke.py')
f=importlib.util.module_from_spec(spec);spec.loader.exec_module(f)
OUT=f.OUT;BIN=ROOT/'target/release/vitrine.exe'
env=dict(os.environ,LOCALAPPDATA=str(OUT/'visual-profile'))
def run(name,args,size=None):
    command=[str(BIN),*args]
    if size:command+=['--ui-size',size,'--shot',str(OUT/(name+'.bmp'))]
    with (OUT/(name+'.log')).open('w',encoding='utf-8') as log:
        subprocess.run(command,env=env,cwd=ROOT,stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000,check=True,timeout=60)
    if size:
        im=Image.open(OUT/(name+'.bmp'));assert im.size==tuple(map(int,size.split('x')))
        im.save(OUT/(name+'.png'));im.thumbnail((1920,1080));im.save(OUT/(name+'-preview.png'))
fixture=f.medium_process(OUT/'REDlauncher.exe',[OUT/'visual-actions.txt'])
try:
    target=f.wait_window('Vitrine Launcher Fixture')
    run('assistant-4k',['--bridge-window',str(target),'--games','0','--frames','180'],'3840x2160')
finally:fixture.terminate();fixture.wait()
run('settings-4k',['--settings','--secao','5','--games','0'],'3840x2160')
run('settings-720p',['--settings','--secao','5','--games','0'],'1280x720')
run('idle-547',['--idle','10','--games','547'])
run('scroll-5000',['--scroll','10','--games','5000'])
print(json.dumps({'captures':['assistant-4k.png','settings-4k.png','settings-720p.png'],
    'measurements':['idle-547.log','scroll-5000.log'],'profile':'isolated; no accounts or cover cache'}))
