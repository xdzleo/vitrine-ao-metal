"""Actual BitTorrent peers + local tracker, fake public-domain test bytes only.
No native windows, external trackers, existing games, or user download profile.
"""
from pathlib import Path
import hashlib,json,os,socket,subprocess,threading,time,urllib.parse
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
ROOT=Path(__file__).resolve().parents[1];OUT=ROOT/'artifacts/torrent-smoke'/str(time.time_ns());OUT.mkdir(parents=True)
def bencode(v):
 if isinstance(v,int):return b'i'+str(v).encode()+b'e'
 if isinstance(v,str):v=v.encode()
 if isinstance(v,bytes):return str(len(v)).encode()+b':'+v
 if isinstance(v,list):return b'l'+b''.join(map(bencode,v))+b'e'
 return b'd'+b''.join(bencode(k)+bencode(v[k]) for k in sorted(v))+b'e'
def port():
 with socket.socket() as s:s.bind(('127.0.0.1',0));return s.getsockname()[1]
seed_port=port();tracker_port=port();seed_dir=OUT/'seed';seed_dir.mkdir()
payload=bytes(range(256))*8192;name='vitrine-public-test.bin';(seed_dir/name).write_bytes(payload)
piece=65536;info={b'name':name.encode(),b'length':len(payload),b'piece length':piece,b'pieces':b''.join(hashlib.sha1(payload[n:n+piece]).digest() for n in range(0,len(payload),piece)),b'private':1}
infohash=hashlib.sha1(bencode(info)).hexdigest();tracker=f'http://127.0.0.1:{tracker_port}/announce'
torrent=bencode({b'announce':tracker.encode(),b'info':info});(OUT/'fixture.torrent').write_bytes(torrent)
class Handler(BaseHTTPRequestHandler):
 def log_message(self,*a):pass
 def do_GET(self):
  if self.path.startswith('/announce'):
   body=bencode({b'interval':1,b'complete':1,b'incomplete':1,b'peers':socket.inet_aton('127.0.0.1')+seed_port.to_bytes(2,'big')})
  elif self.path=='/fixture.torrent':body=torrent
  else:self.send_error(404);return
  self.send_response(200);self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body)
server=ThreadingHTTPServer(('127.0.0.1',tracker_port),Handler);threading.Thread(target=server.serve_forever,daemon=True).start()
seeder=None
try:
 with (OUT/'seed.log').open('w') as log:
  seeder=subprocess.Popen([str(ROOT/'vendor/aria2/aria2c.exe'),'--no-conf','--seed-time=10','--seed-ratio=100','--check-integrity=true','--enable-dht=false','--enable-dht6=false','--bt-enable-lpd=false','--summary-interval=0',f'--listen-port={seed_port}',f'--dir={seed_dir}',str(OUT/'fixture.torrent')],stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
  deadline=time.monotonic()+10
  while True:
   try:
    with socket.create_connection(('127.0.0.1',seed_port),.1):break
   except OSError:
    assert seeder.poll() is None,'Seeder exited'
    assert time.monotonic()<deadline,'Seeder did not start';time.sleep(.05)
  for kind,uri in [('magnet',f'magnet:?xt=urn:btih:{infohash}&tr='+urllib.parse.quote(tracker,safe='')),('torrent-file',f'http://127.0.0.1:{tracker_port}/fixture.torrent')]:
   env=dict(os.environ,VITRINE_TORRENT_FIXTURE=uri,VITRINE_TORRENT_ROOT=str(OUT/kind),VITRINE_TORRENT_SHA256=hashlib.sha256(payload).hexdigest(),MATRIX_TORRENT_AJUSTES='download_rate_limit=262144;enable_dht=0;enable_upnp=0;enable_natpmp=0;enable_lsd=0')
   with (OUT/f'{kind}.log').open('w') as testlog:
    result=subprocess.run(['cargo','test',*(['--profile',os.environ['VITRINE_PROFILE']] if os.environ.get('VITRINE_PROFILE') else []),'--bin','vitrine','torrent_queue_local_peer','--','--ignored','--nocapture'],cwd=ROOT,env=env,stdout=testlog,stderr=subprocess.STDOUT,creationflags=0x08000000,timeout=1200)
   assert result.returncode==0,f'{kind} failed: {OUT/kind}.log'
   print(json.dumps({'transport':kind,'pause_resume':True,'payload_sha256':env['VITRINE_TORRENT_SHA256'],'bytes':len(payload),'visible_windows':0}),flush=True)
finally:
 if seeder and seeder.poll() is None:seeder.kill();seeder.wait()
 server.shutdown();server.server_close()
print(json.dumps({'output':str(OUT)}),flush=True)
