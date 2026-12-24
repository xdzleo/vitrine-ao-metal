"""Fetch the pinned LGPL media runtime, verifying archive and every extracted file."""
from pathlib import Path
import hashlib,io,json,urllib.request,zipfile
ROOT=Path(__file__).resolve().parents[1]
manifest=json.loads((ROOT/'vendor/media/provenance.json').read_text())
request=urllib.request.Request(manifest['url'],headers={'User-Agent':'Vitrine-build'})
with urllib.request.urlopen(request,timeout=120) as response:data=response.read(128*1024*1024+1)
if len(data)>128*1024*1024 or hashlib.sha256(data).hexdigest()!=manifest['sha256']:
    raise SystemExit('Unexpected media archive; nothing installed.')
payload={}
with zipfile.ZipFile(io.BytesIO(data)) as archive:
    for name,expected in manifest['files'].items():
        matches=[f for f in archive.infolist() if f.filename.rsplit('/',1)[-1]==name]
        if len(matches)!=1 or matches[0].file_size!=expected['bytes']:raise SystemExit('Unexpected file: '+name)
        body=archive.read(matches[0])
        if hashlib.sha256(body).hexdigest()!=expected['sha256']:raise SystemExit('Hash mismatch: '+name)
        payload[name]=body
target=ROOT/'runtime/media';target.mkdir(parents=True,exist_ok=True)
for name,body in payload.items():
    temporary=target/(name+'.tmp');temporary.write_bytes(body);temporary.replace(target/name)
print(f'Verified {len(payload)} media runtime files.')
