"""Make a controller-update package from a verified Setup staging directory.
The Program Files supervisor stays installed and owns rollback. Future versions
must explicitly raise minimum-supervisor if they need a new supervisor protocol.
"""
from pathlib import Path
import argparse, hashlib, json, re, zipfile

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('payload',type=Path)
    p.add_argument('--output',required=True,type=Path)
    p.add_argument('--minimum-supervisor',required=True)
    p.add_argument('--allow-dirty',action='store_true')
    a=p.parse_args()
    build=json.loads((a.payload/'BUILD.json').read_text(encoding='utf-8'))
    version=build['version']
    for v in [version,a.minimum_supervisor]:
        if not re.fullmatch(r'(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)',v):
            raise SystemExit('Canonical major.minor.patch required')
    if build['dirty'] and not a.allow_dirty:raise SystemExit('Refusing uncommitted release payload')
    if a.output.exists():raise SystemExit('Output exists; release packages are immutable')
    files={}
    for name,info in build['files'].items():
        data=(a.payload/name).read_bytes()
        if len(data)!=info['bytes'] or hashlib.sha256(data).hexdigest()!=info['sha256']:
            raise SystemExit('Payload does not match BUILD.json: '+name)
        if name!='vitrine_shell.exe':files[name]=data
    files['BUILD.json']=(a.payload/'BUILD.json').read_bytes()
    manifest={'format':1,'version':version,'minimum_supervisor':a.minimum_supervisor,
        'files':{n:{'bytes':len(d),'sha256':hashlib.sha256(d).hexdigest()} for n,d in files.items()}}
    a.output.parent.mkdir(parents=True,exist_ok=True)
    temporary=a.output.with_suffix('.partial')
    with zipfile.ZipFile(temporary,'w',compression=zipfile.ZIP_DEFLATED,compresslevel=6) as archive:
        archive.writestr('UPDATE.json',json.dumps(manifest,ensure_ascii=False).encode('utf-8'))
        for name,data in sorted(files.items()):archive.writestr(name,data)
    temporary.rename(a.output)
    digest=hashlib.sha256(a.output.read_bytes()).hexdigest()
    a.output.with_suffix('.zip.sha256').write_text(f'{digest}  {a.output.name}\n',encoding='ascii')
    print(json.dumps({'package':str(a.output),'sha256':digest,'bytes':a.output.stat().st_size,'files':len(files)}))
if __name__=='__main__':main()
