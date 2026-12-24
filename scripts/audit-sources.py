"""Read-only source availability/schema audit; never downloads listed payloads."""
from pathlib import Path
import concurrent.futures,collections,json,time,urllib.request,urllib.error,urllib.parse
ROOT=Path(__file__).resolve().parents[1];OUT=ROOT/'artifacts/source-audit';OUT.mkdir(parents=True,exist_ok=True)
NAMES=[(name,host) for host in ['legacy','community-mirror'] for name in ['fitgirl','dodi','xatab','onlinefix','kaoskrew','gog','steamrip']]
def inspect(item):
 name,host=item
 url=f'https://hydralinks.cloud/sources/{name}.json' if host=='legacy' else f'https://raw.githubusercontent.com/ArnamentGames/HydraLinks/refs/heads/main/{name}.json'
 start=time.perf_counter()
 result={'source':name,'publisher':host,'url':url,'payload_downloads_attempted':0}
 try:
  with urllib.request.urlopen(urllib.request.Request(url,headers={'User-Agent':'Vitrine-source-validation'}),timeout=30) as response:
   data=response.read(64*1024*1024+1);result['http_status']=response.status
  if len(data)>64*1024*1024:raise ValueError('catalogue_too_large')
  parsed=json.loads(data);rows=parsed['downloads'];assert isinstance(rows,list)
  if host=='community-mirror': (OUT/f'{name}.json').write_bytes(data)
  usable=[r for r in rows if isinstance(r,dict) and isinstance(r.get('title'),str) and isinstance(r.get('uris'),list) and r['uris']]
  uris=[u for r in usable for u in r['uris'] if isinstance(u,str)]
  kinds=collections.Counter('magnet' if u.startswith('magnet:') else 'torrent-file' if urllib.parse.urlsplit(u).path.lower().endswith('.torrent') else urllib.parse.urlsplit(u).scheme for u in uris)
  result.update(entries=len(rows),usable=len(usable),uri_types=dict(kinds),bytes=len(data),schema_valid=True)
 except urllib.error.HTTPError as e:result.update(http_status=e.code,schema_valid=False)
 except Exception as e:result.update(schema_valid=False,error_type=type(e).__name__)
 result['elapsed_ms']=round((time.perf_counter()-start)*1000,1);return result
with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:results=list(pool.map(inspect,NAMES))
(OUT/'result.json').write_text(json.dumps({'checked_at_utc':time.strftime('%Y-%m-%dT%H:%M:%SZ',time.gmtime()),'sources':results},indent=2))
for result in results:print(json.dumps(result),flush=True)
