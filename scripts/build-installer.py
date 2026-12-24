"""Build the Windows installer from an explicit payload, never a developer directory.

Requires Inno Setup 7 and the Microsoft-signed VC_redist.x64.exe. No network,
credential access, app data or tool installation is performed by this script.
"""
from pathlib import Path
import argparse, hashlib, json, os, struct, subprocess, tomllib

ROOT = Path(__file__).resolve().parents[1]

def command(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True, encoding='utf-8').strip()

def powershell(script):
    # Windows PowerShell must not inherit PowerShell 7's incompatible module path.
    env = {k:v for k,v in os.environ.items() if k.lower() != 'psmodulepath'}
    return subprocess.check_output(['powershell', '-NoProfile', '-Command', script],
        cwd=ROOT, text=True, encoding='utf-8', env=env).strip()

def quoted(path):
    return "'" + str(path).replace("'", "''") + "'"

RELEASE = ROOT/'target/release'

def pgo_confirmado():
    # scripts/pgo.sh grava o SHA-256 do vitrine.exe que saiu com PGO; outro exe no lugar nao conta.
    marca = RELEASE/'vitrine.pgo.json'
    if not marca.is_file(): return False
    esperado = json.loads(marca.read_text(encoding='utf-8')).get('sha256')
    return esperado == hashlib.sha256((RELEASE/'vitrine.exe').read_bytes()).hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--iscc', type=Path, default=ROOT/'artifacts/installer-tools/InnoSetup/ISCC.exe')
    p.add_argument('--vc-redist', type=Path, default=ROOT/'artifacts/installer-tools/VC_redist.x64.exe')
    p.add_argument('--gameinput-redist', type=Path, default=ROOT/'artifacts/gameinput-sdk/redist/GameInputRedist.msi')
    p.add_argument('--output-dir',type=Path,help='Optional separate directory for local installer QA')
    p.add_argument('--smoke-test', action='store_true', help='Use a disjoint installation and registry identity')
    # Pasta de build curta: o repositorio fundo demais estoura os 260 caracteres do cl.exe.
    p.add_argument('--target-dir', type=Path, default=ROOT/'target', help='CARGO_TARGET_DIR do build a empacotar')
    p.add_argument('--allow-dirty', action='store_true', help='Development verification only; marks the build manifest')
    args = p.parse_args()
    dirty = bool(command('git', 'status', '--porcelain'))
    if dirty and not args.allow_dirty:
        raise SystemExit('Commit the validated source before building a release installer.')
    global RELEASE
    RELEASE = args.target_dir.resolve()/'release'
    version = tomllib.loads((ROOT/'Cargo.toml').read_text(encoding='utf-8'))['package']['version']
    out = (args.output_dir or ROOT/'artifacts/releases'/version).resolve()
    out.mkdir(parents=True, exist_ok=True)
    stage = out/('payload-test' if args.smoke_test else 'payload')
    # Refuse stale staging files instead of silently shipping them.
    if stage.exists():
        raise SystemExit(f'Staging directory already exists: {stage}. Review/remove it before rebuilding.')
    vc = json.loads(powershell(
        f"$p={quoted(args.vc_redist.resolve())}; $s=Get-AuthenticodeSignature -LiteralPath $p; "
        "@{status=[string]$s.Status; publisher=$s.SignerCertificate.Subject; "
        "version=(Get-Item -LiteralPath $p).VersionInfo.FileVersion} | ConvertTo-Json -Compress"))
    if vc['status'] != 'Valid' or 'O=Microsoft Corporation' not in vc['publisher']:
        raise SystemExit('Visual C++ redistributable signature is not valid Microsoft code.')
    gi = json.loads(powershell(f"$s=Get-AuthenticodeSignature -LiteralPath {quoted(args.gameinput_redist.resolve())}; "
        "@{status=[string]$s.Status;publisher=$s.SignerCertificate.Subject}|ConvertTo-Json -Compress"))
    if gi['status'] != 'Valid' or 'O=Microsoft Corporation' not in gi['publisher']:
        raise SystemExit('GameInput redistributable signature is not valid Microsoft code.')
    payload = {}
    def add(source, name):
        payload[name] = Path(source).read_bytes()
    for name in ['vitrine.exe', 'vitrine_cli.exe', 'vitrine_shell.exe', 'steam_achievements.exe', 'ui_bridge.exe', 'torrent_host.exe', 'vitrine_sensor.exe', 'vitrine_toast.exe', 'dstorage.dll', 'dstoragecore.dll']:
        add(RELEASE/name, name)
        if not payload[name].startswith(b'MZ'): raise SystemExit(f'Invalid PE: {name}')
    # Compatibilidade sem foco: cada arquitetura leva somente a DLL e seu auxiliar.
    for arch in ['x64', 'x86']:
        for name in ['vitrine_background.dll', 'vitrine_background_host.exe']:
            add(RELEASE/'media/background'/arch/name, 'media/background/'+arch+'/'+name)
    # Conquistas de Switch: o motor do TrophyNX (GPL) e as listas dele, num programa a parte.
    add(RELEASE/'media/trophynx/trophynx_host.exe', 'media/trophynx/trophynx_host.exe')
    add(RELEASE/'media/trophynx/listas.json', 'media/trophynx/listas.json')
    # A guarda da barra de tarefas, carregada dentro do Explorer (ver `barra_tarefas`).
    add(RELEASE/'media/tungsten_barra.dll', 'media/tungsten_barra.dll')
    # O ajuste do DLSS 5 com o jogo aberto, carregado pelo mod dele (ver `dlss5`).
    for name in ['matrix-dlss5.addon64', 'matrix-dlss5.addon32']:
        add(RELEASE/'media/dlss5'/name, 'media/dlss5/'+name)
    for name in ['LICENSE', 'LEIAME.md']:
        add(ROOT/'native/trophynx'/name, 'licenses/trophynx/'+name)
    for name in ['LICENSE.txt', 'provenance.json']:
        add(ROOT/'vendor/minhook'/name, 'licenses/minhook/'+name)
    # EasyFPS: o PawnIO e o modulo AMDFamily17 vao embutidos no vitrine_sensor.exe.
    for name in ['NOTICES.md','PawnIO.Modules-COPYING.txt']:
        add(ROOT/'assets/easyfps'/name,'licenses/easyfps/'+name)
    torrent=json.loads((ROOT/'vendor/aria2/provenance.json').read_text())
    for name,expected in torrent['files'].items():
        path=RELEASE/'media'/name if name=='aria2c.exe' else ROOT/'vendor/aria2'/name
        data=path.read_bytes()
        if len(data)!=expected['bytes'] or hashlib.sha256(data).hexdigest()!=expected['sha256']: raise SystemExit('Unverified torrent runtime: '+name)
        payload['media/'+name if name=='aria2c.exe' else 'licenses/aria2/'+name]=data
    source=ROOT/'vendor/aria2/aria2-1.37.0.tar.xz'
    if hashlib.sha256(source.read_bytes()).hexdigest()!=torrent['source_sha256']: raise SystemExit('Unverified torrent source archive')
    for name in ['aria2-1.37.0.tar.xz','provenance.json','NOTICES.md']:
        add(ROOT/'vendor/aria2'/name,'licenses/aria2/'+name)
    hatchzip=json.loads((ROOT/'vendor/hatchzip/provenance.json').read_text())
    for name,expected in hatchzip['files'].items():
        path=RELEASE/'media'/name if name=='hatchzip.exe' else ROOT/'vendor/hatchzip'/name
        data=path.read_bytes()
        if len(data)!=expected['bytes'] or hashlib.sha256(data).hexdigest()!=expected['sha256']: raise SystemExit('Unverified extractor: '+name)
        payload['media/'+name if name=='hatchzip.exe' else 'licenses/hatchzip/'+name]=data
    for name in ['provenance.json','NOTICES.md']:
        add(ROOT/'vendor/hatchzip'/name,'licenses/hatchzip/'+name)
    magnets=json.loads((ROOT/'vendor/hydra-torrent/provenance.json').read_text())
    for name,expected in magnets['files'].items():
        path=RELEASE/'media'/name if name=='hydra_torrent_bridge.dll' else ROOT/'vendor/hydra-torrent'/name
        data=path.read_bytes()
        if len(data)!=expected['bytes'] or hashlib.sha256(data).hexdigest()!=expected['sha256']: raise SystemExit('Unverified magnet engine: '+name)
        payload['media/'+name if name=='hydra_torrent_bridge.dll' else 'licenses/hydra-torrent/'+name]=data
    for name in ['provenance.json','NOTICES.md']:
        add(ROOT/'vendor/hydra-torrent'/name,'licenses/hydra-torrent/'+name)
    for pasta,nome in [('innoextract','innoextract.exe'),('unarc-host','unarc_host.exe'),('xodus','xodus-cli.exe')]:
        origem=json.loads((ROOT/'vendor'/pasta/'provenance.json').read_text())
        # O Xodus leva o serviço e o runtime aberto do Nexus para dentro de media/.
        destinos={nome:'media/'+nome}
        if pasta=='xodus': destinos.update({'xodus-service.exe':'media/xodus-service.exe','xgameruntime.dll':'media/xbox-runtime/xgameruntime.dll','gamingtcui.dll':'media/xbox-runtime/gamingtcui.dll'})
        for name,expected in origem['files'].items():
            path=RELEASE/destinos[name] if name in destinos else ROOT/'vendor'/pasta/name
            data=path.read_bytes()
            if len(data)!=expected['bytes'] or hashlib.sha256(data).hexdigest()!=expected['sha256']: raise SystemExit('Unverified DODI tool: '+name)
            payload[destinos.get(name,'licenses/'+pasta+'/'+name)]=data
        add(ROOT/'vendor'/pasta/'provenance.json','licenses/'+pasta+'/provenance.json')
    add(ROOT/'vendor/innoextract/NOTICES.md','licenses/innoextract/NOTICES.md')
    add(ROOT/'vendor/xodus/LICENSE-GPL-3.0.txt','licenses/xodus/LICENSE-GPL-3.0.txt')
    add(ROOT/'vendor/xodus/LICENSE-xgameruntime-LGPL-2.1.txt','licenses/xodus/LICENSE-xgameruntime-LGPL-2.1.txt')
    media=json.loads((ROOT/'vendor/media/provenance.json').read_text())
    for name,expected in media['files'].items():
        data=(RELEASE/'media'/name).read_bytes()
        if len(data)!=expected['bytes'] or hashlib.sha256(data).hexdigest()!=expected['sha256']: raise SystemExit('Unverified media runtime: '+name)
        payload['media/'+name]=data
    add(ROOT/'vendor/media/provenance.json','licenses/media/provenance.json')
    add(ROOT/'vendor/media/NOTICES.md','licenses/media/NOTICES.md')
    add(ROOT/'vendor/media/GPLv3.txt','licenses/media/GPLv3.txt')
    supervisor = payload['vitrine_shell.exe']; supervisor_pe=struct.unpack_from('<I',supervisor,60)[0]
    if struct.unpack_from('<H',supervisor,supervisor_pe+24+68)[0] != 2: raise SystemExit('Supervisor must be Windows GUI.')
    image = payload['vitrine.exe']; pe = struct.unpack_from('<I', image, 60)[0]
    if struct.unpack_from('<H', image, pe+24+68)[0] != 2:
        raise SystemExit('vitrine.exe must use Windows GUI subsystem, without a console.')
    binary_version = powershell(f"(Get-Item -LiteralPath {quoted(RELEASE/'vitrine.exe')}).VersionInfo.ProductVersion")
    if binary_version != version+'.0': raise SystemExit('Stale executable version: '+binary_version)
    supervisor_version = powershell(f"(Get-Item -LiteralPath {quoted(RELEASE/'vitrine_shell.exe')}).VersionInfo.ProductVersion")
    if supervisor_version != version+'.0': raise SystemExit('Stale supervisor version: '+supervisor_version)
    for name in ['ambient', 'symbols', 'brand', 'controllers']:
        rel = f'assets/console/{name}/61a273e74ec6fc88.bc7'
        add(RELEASE/rel, rel)
        if payload[rel] != (ROOT/rel).read_bytes(): raise SystemExit('Stale art: '+name)
    # A abertura: as três camadas (ver src/abertura.rs), pelo nome do arquivo no cache.
    for path in sorted((ROOT/'assets/console/boot').glob('*.bc7')):
        rel = 'assets/console/boot/'+path.name
        add(RELEASE/rel, rel)
        if payload[rel] != path.read_bytes(): raise SystemExit('Stale art: boot '+path.name)
    if sum(1 for k in payload if k.startswith('assets/console/boot/')) != 3: raise SystemExit('A abertura precisa das 3 camadas')
    for name in ['CONTROLLER-NOTICES.md', 'controller-provenance.json']:
        add(ROOT/'assets/console'/name, 'licenses/controllers/'+name)
    add(ROOT/'assets/console/icones/PHOSPHOR-LICENSE.txt', 'licenses/icons/PHOSPHOR-LICENSE.txt')
    # A letra vai embutida no vitrine.exe; a OFL pede a licença junto.
    add(ROOT/'assets/console/fontes/OFL.txt', 'licenses/fonts/TungstenSans-OFL.txt')
    # A letra dos títulos do tema Matrix (Chakra Petch), também embutida e também OFL.
    add(ROOT/'assets/console/fontes/CHAKRAPETCH-OFL.txt', 'licenses/fonts/ChakraPetch-OFL.txt')
    # O tema PS5ish (MIT) e a Lato (OFL): imagens e letra vão embutidas no vitrine.exe.
    add(ROOT/'assets/temas/ps5ish/LICENSE', 'licenses/ps5ish/LICENSE')
    add(ROOT/'assets/temas/ps5ish/imagens/ORIGEM.md', 'licenses/ps5ish/ORIGEM.md')
    add(ROOT/'assets/console/fontes/LATO-OFL.txt', 'licenses/fonts/Lato-OFL.txt')
    # O crédito dos temas Xbox 360 (Metro e Blades), refeitos do DashX360.
    add(ROOT/'assets/temas/dashx360/CREDITOS.md', 'licenses/dashx360/CREDITOS.md')
    for name in ['NOTICES.md', 'Hydra-MIT.txt', 'NotoSans-OFL.txt', 'provenance.json']:
        add(ROOT/'assets/notifications'/name, 'licenses/notifications/'+name)
    add(ROOT/'docs/GUIA.html', 'docs/GUIA.html')
    add(ROOT/f'docs/RELEASE-{version}.md', 'docs/RELEASE-NOTES.md')
    add(ROOT/'docs/INSTALACAO.md', 'docs/INSTALACAO.md')
    add(ROOT/'docs/RECUPERACAO.md', 'docs/RECUPERACAO.md')
    add(ROOT/'docs/CONSOLE-MENU.md', 'docs/CONSOLE-MENU.md')
    add(ROOT/'docs/SETTINGS-CONSOLE.md', 'docs/SETTINGS-CONSOLE.md')
    add(ROOT/'docs/CLASSICS-ART.md', 'docs/CLASSICS-ART.md')
    add(ROOT/'docs/ASSISTENTE.md', 'docs/ASSISTENTE.md')
    add(ROOT/'docs/TESTES.md', 'docs/TESTES.md')
    add(ROOT/'docs/DUAS-TELAS.md', 'docs/DUAS-TELAS.md')
    add(ROOT/'docs/DOWNLOADS-CLASSICOS.md', 'docs/DOWNLOADS-CLASSICOS.md')
    add(ROOT/'docs/PENDENCIAS-CONSOLE.md', 'docs/PENDENCIAS-CONSOLE.md')
    add(ROOT/'docs/HYPER-CONSOLE.md', 'docs/HYPER-CONSOLE.md')
    add(ROOT/'docs/SISTEMA-CONSOLE.md', 'docs/SISTEMA-CONSOLE.md')
    add(ROOT/'docs/ATUALIZACOES.md','docs/ATUALIZACOES.md')
    add(ROOT/'launcher_profiles/builtin.json','launcher_profiles/builtin.json')
    add(ROOT/'vendor/gameinput/LICENSE.txt','licenses/GameInput-LICENSE.txt')
    add(ROOT/'vendor/gameinput/provenance.json','licenses/GameInput-provenance.json')
    add(ROOT/'runtime_src/DirectStorage-LICENSE.txt', 'licenses/DirectStorage-LICENSE.txt')
    manifest = {'version': version, 'commit': command('git', 'rev-parse', 'HEAD'), 'dirty': dirty,
        'rustc': command('rustc', '--version'), 'target_cpu': 'x86-64-v3', 'lto': 'fat', 'pgo': pgo_confirmado(),
        'subsystem': 'Windows GUI', 'scope': 'machine', 'vc_runtime': vc['version'],
        'vc_redist_sha256': hashlib.sha256(args.vc_redist.read_bytes()).hexdigest(),
        'gameinput_version':'3.5.270', 'gameinput_redist_sha256':hashlib.sha256(args.gameinput_redist.read_bytes()).hexdigest(),
        'files': {n:{'bytes':len(d), 'sha256':hashlib.sha256(d).hexdigest()} for n,d in sorted(payload.items())}}
    payload['BUILD.json'] = (json.dumps(manifest, indent=2)+'\n').encode()
    for name, data in payload.items():
        target = stage/name; target.parent.mkdir(parents=True, exist_ok=True); target.write_bytes(data)
    argv = [str(args.iscc.resolve()), '/Qp', f'/DAppVersion={version}', f'/DPayloadDir={stage}',
            f'/DOutputDir={out}', f'/DVcRedist={args.vc_redist.resolve()}', f'/DVcVersion={vc["version"]}',f'/DGameInputRedist={args.gameinput_redist.resolve()}']
    if args.smoke_test: argv.append('/DSmokeTest')
    subprocess.run(argv+[str(ROOT/'installer/Vitrine.iss')], cwd=ROOT, check=True)
    setup = out/('Vitrine-Installer-Test-Setup.exe' if args.smoke_test else f'Vitrine-{version}-Setup.exe')
    digest = hashlib.sha256(setup.read_bytes()).hexdigest()
    setup.with_suffix('.exe.sha256').write_text(f'{digest}  {setup.name}\n', encoding='ascii')
    print(json.dumps({'installer':str(setup), 'bytes':setup.stat().st_size,'sha256':digest,'files':len(payload),'dirty':dirty}))

if __name__ == '__main__':
    main()
