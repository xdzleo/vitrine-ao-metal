"""Nada do que se aperta no menu do Tungsten chega ao jogo de trás.

Um jogo falso, escondido, lê o controle de todos os jeitos. O componente entra nele no modo
leve, como o Tungsten faz, e o teste confere, para cada leitor: o comando chega com o jogo em
uso, não chega com o menu aberto, o botão que fecha o menu não vira comando, e o seguinte
chega. Nenhum jogo é aberto, nenhuma janela aparece e nenhuma toma a frente.

    python scripts/controle-no-menu-smoke.py [--profile debug] [--arch x64|x86]

XInput, DirectInput e GameInput vêm de uma DLL de mentira; o leitor do Windows
(Windows.Gaming.Input) é o de verdade, com o controle virtual do próprio Windows.
"""
from pathlib import Path
import argparse, ctypes as C, importlib.util, json, mmap, os, shutil, subprocess, sys, tempfile, threading, time

RAIZ = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('base', RAIZ/'scripts/game-background-smoke.py')
base = importlib.util.module_from_spec(spec); spec.loader.exec_module(base)
K, U = base.KERNEL, base.USER
K.CreateEventW.restype = C.c_void_p
K.SetEvent.argtypes = K.ResetEvent.argtypes = [C.c_void_p]
VCVARS = r'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvarsall.bat'

def compilar(pasta, arch):
    fonte = RAIZ/'native/background'
    bat = pasta/'c.bat'
    bat.write_text(f'''@echo off
call "{VCVARS}" {'x64' if arch == 'x64' else 'x64_x86'} >nul
cl /nologo /O2 /MT /EHsc /std:c++17 /utf-8 /DUNICODE /D_UNICODE /I"%WindowsSdkDir%Include\\%WindowsSDKVersion%cppwinrt" "{fonte/'leitor_controle.cpp'}" /Fe:leitor.exe /link /SUBSYSTEM:WINDOWS /ENTRY:wmainCRTStartup user32.lib || exit /b 1
cl /nologo /LD /O2 /MT /EHsc /std:c++17 /utf-8 /DUNICODE /D_UNICODE "{fonte/'controles_falsos.cpp'}" /Fe:falsos.dll /link /DEF:"{fonte/'controles_falsos.def'}" user32.lib dxguid.lib || exit /b 1
''', encoding='utf-8')
    r = subprocess.run(['cmd', '/c', str(bat)], cwd=pasta, capture_output=True, text=True, errors='replace')
    assert r.returncode == 0, r.stdout[-3000:]

class Virtual:
    def __init__(self):
        self.p = subprocess.Popen(['powershell', '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', str(RAIZ/'scripts/controle_virtual.ps1')],
                                  stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, creationflags=0x08000000)
        assert self.p.stdout.readline().strip() == 'pronto'
    def manda(self, c):
        self.p.stdin.write(c + '\n'); self.p.stdin.flush(); self.p.stdout.readline()
    def fim(self):
        self.p.stdin.write('fim\n'); self.p.stdin.flush(); self.p.wait(10)

def main():
    a = argparse.ArgumentParser(); a.add_argument('--profile', default='debug'); a.add_argument('--arch', default='x64', choices=['x64', 'x86'])
    a = a.parse_args()
    pasta = Path(tempfile.mkdtemp(prefix='controle-menu-')); jogo = pasta/'jogo'; jogo.mkdir()
    compilar(pasta, a.arch)
    shutil.copyfile(pasta/'leitor.exe', jogo/'leitor.exe')
    for n in ['xinput1_4.dll', 'xinput9_1_0.dll', 'dinput8.dll', 'GameInput.dll']: shutil.copyfile(pasta/'falsos.dll', jogo/n)
    apertado = K.CreateEventW(None, True, False, 'Local\\Vitrine.Teste.Apertado')
    pausa = K.CreateEventW(None, True, False, 'Local\\Vitrine.Teste.Pausa')
    controle = Virtual(); saida = jogo/'s.json'
    app = subprocess.Popen([str(jogo/'leitor.exe'), 'escondido', str(saida)], cwd=jogo, creationflags=0x08000000)
    parar = threading.Event(); erros = []
    def estado():
        for _ in range(40):
            try: return json.loads(saida.read_text())
            except (OSError, ValueError): time.sleep(.05)
        raise AssertionError('o jogo falso não respondeu')
    def aperta(sim):
        (K.SetEvent if sim else K.ResetEvent)(apertado); controle.manda('tudo A,DPadDown' if sim else 'solta')
        if sim: U.keybd_event(0xFF, 0, 0, 0); U.keybd_event(0xFF, 0, 2, 0)
    def medir(f):
        time.sleep(.25); x = estado(); f(); time.sleep(.25); y = estado()
        return {k: (y[k][0]-x[k][0], y[k][1]-x[k][1]) for k in y if isinstance(y[k], list)}
    def toques():
        for _ in range(4): aperta(True); time.sleep(.12); aperta(False); time.sleep(.12)
    try:
        time.sleep(2); s = estado(); born = base.creation(app.pid)
        mapa = mmap.mmap(-1, 64, tagname=f'Local\\Vitrine.Background.{app.pid}.{born}'); m = base.Shared.from_buffer(mapa)
        m.magic, m.version, m.game_pid, m.game_created = 0x56424731, 1, app.pid, born
        m.owner_created, m.owner_pid, m.window, m.enabled = base.creation(os.getpid()), os.getpid(), s['janela'], 2
        m.heartbeat = K.GetTickCount64()
        def pulso():
            while not parar.wait(.1): m.heartbeat = K.GetTickCount64()
        threading.Thread(target=pulso, daemon=True).start()
        sem = medir(toques)
        vivos = [k for k, v in sem.items() if v[1]]
        host = RAIZ/'target'/a.profile/'media/background'/a.arch/'vitrine_background_host.exe'
        r = subprocess.run([str(host), str(app.pid), str(born), str(jogo/'leitor.exe'), str(s['janela']), str(jogo), 'menu'], capture_output=True, text=True, timeout=15)
        assert r.returncode == 0, (r.returncode, r.stderr)
        time.sleep(1.2)
        fases = {'sem o componente': sem}
        assert m.error & 0x100 and not m.error & 0x200, hex(m.error)
        fases['jogando'] = medir(toques)
        m.reserved = 2; fases['menu aberto'] = medir(toques)
        aperta(True); time.sleep(.2)
        def fecha(): m.reserved = 0; time.sleep(.5)
        fases['menu fecha com o botão apertado'] = medir(fecha)
        aperta(False); time.sleep(.3)
        fases['de volta ao jogo'] = medir(toques)
        # O jogo que para de ler com o menu na frente: o primeiro que ele lê já é depois.
        K.SetEvent(pausa); m.reserved = 2; time.sleep(.3); toques(); aperta(True); time.sleep(.2)
        def volta(): m.reserved = 0; K.ResetEvent(pausa); time.sleep(.5)
        fases['volta a ler depois do menu'] = medir(volta)
        aperta(False); time.sleep(.3)
        fases['e segue o jogo'] = medir(toques)
        # Tungsten fechado no meio do menu: o jogo não pode ficar mudo.
        m.reserved = 2; time.sleep(.3); parar.set(); time.sleep(3)
        fases['tungsten sumiu'] = medir(toques)
        for nome, f in fases.items():
            print(f'{nome:34}', ' '.join(f'{k}={f[k][1]}/{f[k][0]}' for k in vivos))
        for nome in ['jogando', 'de volta ao jogo', 'e segue o jogo', 'tungsten sumiu']:
            erros += [f'{nome}: {k} parou de receber' for k in vivos if not fases[nome][k][1]]
        for nome in ['menu aberto', 'menu fecha com o botão apertado', 'volta a ler depois do menu']:
            erros += [f'{nome}: {k} recebeu {fases[nome][k][1]}' for k in vivos if fases[nome][k][1]]
        for k in ['xinput1_4', 'gameinput', 'windows_gaming_input', 'dinput_fundo']:
            if k in vivos and not fases['menu aberto'][k][0]: erros.append(f'{k}: o controle sumiu em vez de ficar parado')
        for k in ['xinput1_4', 'xinput1_4_ex', 'xinput9_1_0', 'xinput_keystroke', 'gameinput', 'gameinput_proxima', 'dinput_fundo', 'dinput_buffer', 'raw_tecla', 'windows_gaming_input', 'wgi_cru']:
            if k not in vivos: erros.append(f'{k}: não foi exercitado')
        if app.poll() is not None: erros.append('o jogo falso caiu')
        if U.GetForegroundWindow() == s['janela']: erros.append('o jogo falso tomou a frente')
    finally:
        parar.set(); K.ResetEvent(apertado); K.ResetEvent(pausa); app.kill(); app.wait(); controle.fim()
        shutil.rmtree(pasta, ignore_errors=True)
    print('\n'.join(erros) or 'OK'); return bool(erros)

if __name__ == '__main__': sys.exit(main())
