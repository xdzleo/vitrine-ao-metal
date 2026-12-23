"""O menu rápido por cima do jogo, com um jogo de mentira animado em tela cheia.

Uso: python scripts/menu-sobre-jogo-smoke.py [vitrine.exe] [pasta de saída] [tema]. Toma a tela
por uns 15 s. Perfil separado, sem som. Nada de Steam, Xbox ou jogo real.
Com `--controle` no fim, o jogo falso também lê o controle (as DLLs de mentira de
`controle-no-menu-smoke.py`): o que se aperta com o menu aberto não pode chegar nele.
Mede: quando o menu sobe, se a tela pisca (algum quadro sem o jogo) e se o jogo anda atrás dele.
"""
import ctypes as C, ctypes.wintypes as W, json, os, shutil, subprocess, sys, threading, time
from pathlib import Path
from PIL import Image, ImageGrab

CONTROLE = '--controle' in sys.argv
if CONTROLE: sys.argv.remove('--controle')
VIDEO = next((a[8:] for a in sys.argv if a.startswith('--video=')), '')  # dx9, dx11 ou dx11flip: tela cheia exclusiva
sys.argv = [a for a in sys.argv if not a.startswith('--video=')]
if VIDEO: CONTROLE = True
DEMORA = int(next((a[9:] for a in sys.argv if a.startswith('--demora=')), 0))  # ms do jogo falso antes de pedir a tela cheia
sys.argv = [a for a in sys.argv if not a.startswith('--demora=')]
CALMA = float(next((a[8:] for a in sys.argv if a.startswith('--calma=')), 0))  # segundos a mais em cada fase, para ver o que o monitor faz sozinho
sys.argv = [a for a in sys.argv if not a.startswith('--calma=')]
ROOT = Path(__file__).resolve().parents[1]
BIN = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / 'target/release/vitrine.exe'
OUT = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else ROOT / 'artifacts/menu-sobre-jogo'
TEMA = sys.argv[3] if len(sys.argv) > 3 else 'ps5ish'
OUT.mkdir(parents=True, exist_ok=True)
U = C.WinDLL('user32', use_last_error=True)
U.SetProcessDpiAwarenessContext(C.c_void_p(-4))
U.GetForegroundWindow.restype = W.HWND
U.GetAncestor.restype = W.HWND; U.GetAncestor.argtypes = [W.HWND, W.UINT]
U.WindowFromPoint.restype = W.HWND; U.WindowFromPoint.argtypes = [W.POINT]
U.PostMessageW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
U.GetWindowThreadProcessId.argtypes = [W.HWND, C.POINTER(W.DWORD)]
CB = C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
U.EnumWindows.argtypes = [CB, W.LPARAM]
U.GetWindowTextW.argtypes = [W.HWND, W.LPWSTR, C.c_int]

def janelas():
    achadas = []
    @CB
    def v(h, _):
        t = C.create_unicode_buffer(256); U.GetWindowTextW(h, t, 256); pid = W.DWORD()
        U.GetWindowThreadProcessId(h, C.byref(pid)); achadas.append((h, pid.value, t.value)); return True
    U.EnumWindows(v, 0); return achadas
def frente(): return U.GetAncestor(U.GetForegroundWindow(), 2)
def titulo(h):
    t = C.create_unicode_buffer(256); U.GetWindowTextW(h, t, 256); return t.value
def classe(h):
    t = C.create_unicode_buffer(256); U.GetClassNameW(W.HWND(h), t, 256); return f' [{t.value}]'
def esperar(cond, s, o_que):
    fim = time.monotonic() + s
    while time.monotonic() < fim:
        v = cond()
        if v: return v
        time.sleep(0.005)
    raise AssertionError(f'esperando {o_que}; na frente: {titulo(frente())!r}')

G = C.WinDLL('gdi32')
for f in (U.GetDC, G.CreateCompatibleDC, G.CreateCompatibleBitmap, G.SelectObject): f.restype = W.HANDLE
U.GetDC.argtypes = [W.HWND]; G.CreateCompatibleDC.argtypes = [W.HANDLE]; G.CreateCompatibleBitmap.argtypes = [W.HANDLE, C.c_int, C.c_int]
G.SelectObject.argtypes = [W.HANDLE, W.HANDLE]; G.SetStretchBltMode.argtypes = [W.HANDLE, C.c_int]
G.StretchBlt.argtypes = [W.HANDLE] + [C.c_int] * 4 + [W.HANDLE] + [C.c_int] * 4 + [W.DWORD]
G.GetDIBits.argtypes = [W.HANDLE, W.HANDLE, W.UINT, W.UINT, C.c_void_p, C.c_void_p, W.UINT]
class Foto:
    """A tela em 480x270, uns 60 vezes por segundo (o ImageGrab não passa de 7)."""
    def __init__(self):
        self.tela = U.GetDC(None); self.dc = G.CreateCompatibleDC(self.tela); self.bmp = G.CreateCompatibleBitmap(self.tela, 480, 270)
        G.SelectObject(self.dc, self.bmp); G.SetStretchBltMode(self.dc, 3); self.buf = C.create_string_buffer(480 * 270 * 4)
        self.info = (C.c_int32 * 11)(40, 480, -270, 1 | 32 << 16, 0, 0, 0, 0, 0, 0, 0); self.w, self.h = U.GetSystemMetrics(0), U.GetSystemMetrics(1)
    def tirar(self):
        G.StretchBlt(self.dc, 0, 0, 480, 270, self.tela, 0, 0, self.w, self.h, 0x00CC0020)
        G.GetDIBits(self.dc, self.bmp, 0, 270, self.buf, self.info, 0)
        return self.buf.raw

# Fundo verde vivo com uma faixa magenta que anda: as duas cores não existem nos temas.
exe = OUT / 'jogo/JogoFalso.exe'; exe.parent.mkdir(exist_ok=True)
fonte = OUT / 'JogoFalso.cs'
fonte.write_text(r'''using System; using System.Drawing; using System.Windows.Forms; using System.Runtime.InteropServices;
class J : Form {
  [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr c);
  int n;
  J() { Text = "Jogo falso"; DoubleBuffered = true; FormBorderStyle = FormBorderStyle.None; StartPosition = FormStartPosition.Manual; Bounds = Screen.PrimaryScreen.Bounds;
    var a = new Timer(); a.Interval = 15; a.Tick += (x, y) => { n++; Invalidate(); }; a.Start();
    var t = new Timer(); t.Interval = 40000; t.Tick += (x, y) => Close(); t.Start(); }
  protected override void OnPaint(PaintEventArgs e) { e.Graphics.Clear(Color.FromArgb(40, 200, 60));
    int w = Width / 10; e.Graphics.FillRectangle(Brushes.Magenta, (n * 12) % (Width + w) - w, 0, w, Height); }
  [STAThread] static void Main() { SetProcessDpiAwarenessContext(new IntPtr(-4)); Application.Run(new J()); }
}''', encoding='utf-8')
if CONTROLE:
    import importlib.util, tempfile
    spec = importlib.util.spec_from_file_location('controle', ROOT / 'scripts/controle-no-menu-smoke.py')
    controle = importlib.util.module_from_spec(spec); spec.loader.exec_module(controle)
    obra = Path(tempfile.mkdtemp(prefix='jogo-falso-')); controle.compilar(obra, 'x64'); shutil.copyfile(obra / 'leitor.exe', exe)
    for n in ['xinput1_4.dll', 'xinput9_1_0.dll', 'dinput8.dll', 'GameInput.dll']: shutil.copyfile(obra / 'falsos.dll', exe.parent / n)
    shutil.rmtree(obra, ignore_errors=True)
    (exe.parent / 'video.txt').write_text(f'{VIDEO} {DEMORA}')
    aperto = controle.K.CreateEventW(None, True, False, 'Local\\Vitrine.Teste.Apertado')
    def lido():
        for _ in range(40):
            try: return json.loads((exe.parent / 's.json').read_text())
            except (OSError, ValueError): time.sleep(.03)
    def apertos(f=None):
        time.sleep(.25); a = lido()
        if f: f()
        else:
            for _ in range(4): controle.K.SetEvent(aperto); time.sleep(.1); controle.K.ResetEvent(aperto); time.sleep(.1)
        time.sleep(.25); b = lido()
        return {k: b[k][1] - a[k][1] for k in ['xinput1_4', 'xinput1_4_ex', 'xinput9_1_0', 'xinput_keystroke', 'gameinput', 'gameinput_proxima', 'dinput_fundo', 'dinput_buffer']}
else: subprocess.run([r'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe', '/nologo', '/target:winexe', '/r:System.Windows.Forms.dll', '/r:System.Drawing.dll', '/out:' + str(exe), str(fonte)], check=True)
# O Tungsten desliga os avisos do Firewall enquanto roda e guarda o valor antigo no perfil, que
# aqui é descartável: quem devolve é o teste, tenha o app fechado direito ou não.
def avisos():
    r = subprocess.run(['powershell', '-NoProfile', '-Command', 'Get-NetFirewallProfile | % { "$($_.Name)=$($_.NotifyOnListen)" }'], capture_output=True, text=True, check=True)
    return dict(l.strip().split('=') for l in r.stdout.splitlines() if '=' in l)
AVISOS = avisos()
perfil = OUT / 'perfil'
shutil.rmtree(perfil, ignore_errors=True)
(perfil / 'Vitrine').mkdir(parents=True)
(perfil / 'Vitrine/preferencias.txt').write_text(f'som=0\nassistente_apps=0\ntema={TEMA}\nbarra_tarefas=0\nbarras_todas=0\ncontrole_total=0\ntela_cheia=0\ncelular=0\nabertura=0\nanimacoes=sempre\n', encoding='utf-8')
log = (OUT / 'vitrine.log').open('w', encoding='utf-8')
app = subprocess.Popen([str(BIN), '--session-test-first', str(exe)], cwd=str(BIN.parent), env=dict(os.environ, LOCALAPPDATA=str(perfil), VITRINE_SEM_ABERTURA='1', VITRINE_DIAG='1'), stdout=log, stderr=subprocess.STDOUT, creationflags=0x08000000 | 0x20)  # a de sempre, mesmo com o teste em prioridade baixa
fotos, gravando, parar = [], threading.Event(), threading.Event()
def fotografar():
    maquina = Foto()
    while not parar.is_set():
        if gravando.is_set():
            t = time.perf_counter(); fotos.append((t, maquina.tirar(), titulo(frente()) + classe(frente()) + '|' + titulo(U.GetAncestor(U.WindowFromPoint(W.POINT(900, 900)), 2)))); time.sleep(0.004)
        else: time.sleep(0.005)
threading.Thread(target=fotografar, daemon=True).start()
ordem = []
def vigiar():
    # A cada mudança: qual das duas janelas está por cima, "sempre no topo" (T), e onde.
    while not parar.is_set():
        if gravando.is_set():
            v = []
            for h, pid, t in janelas():
                if t in ('Tungsten', 'Jogo falso') and U.IsWindowVisible(W.HWND(h)):
                    q = W.RECT(); U.GetWindowRect(W.HWND(h), C.byref(q))
                    v.append(f"{t[0]}{'T' if U.GetWindowLongW(W.HWND(h), -20) & 8 else ''}{'min' if U.IsIconic(W.HWND(h)) else ''} {q.left},{q.top},{q.right},{q.bottom}")
            if not ordem or ordem[-1][1] != v: ordem.append((time.perf_counter(), v))
        time.sleep(0.003)
threading.Thread(target=vigiar, daemon=True).start()
# O SINAL DO MONITOR, num processo à parte (ver `sinal_do_monitor.py`): a tela não pode apagar.
sinal = subprocess.Popen([sys.executable, '-u', str(ROOT / 'scripts/sinal_do_monitor.py'), '300'], stdout=subprocess.PIPE, text=True, creationflags=0x08000000 | 0x80)  # prioridade alta: sem CPU, ele acusaria faltas que não houve
def hora(t): return time.strftime('%H:%M:%S', time.localtime(time.time() - time.perf_counter() + t)) + '.%03d' % ((time.time() - time.perf_counter() + t) % 1 * 1000)
rel = {'tema': TEMA}
def cpu():
    a = [C.c_uint64() for _ in range(4)]; C.windll.kernel32.GetProcessTimes(W.HANDLE(int(app._handle)), *map(C.byref, a)); return (a[2].value + a[3].value) / 1e4
def e_jogo(p):
    r, g, b = p
    return (g > r * 1.5 and g > b * 1.5 and g > 8) or (r > g * 1.8 and b > g * 1.8 and r > 8)
def faixa(im):
    x = [i for i in range(480) if (lambda p: p[0] > p[1] * 1.8 and p[2] > p[1] * 1.8)(im.getpixel((i, 135)))]
    return sum(x) / len(x) if x else None
try:
    painel = esperar(lambda: next((w[0] for w in janelas() if w[1] == app.pid and w[2] == 'Tungsten'), None), 90, 'a dashboard')
    jogo = esperar(lambda: next((w[0] for w in janelas() if w[2] == 'Jogo falso'), None), 60, 'o jogo falso'); visto = time.perf_counter()
    try: esperar(lambda: frente() == jogo, 4, 'o jogo na frente')
    except AssertionError:
        # Um aviso do Windows segurando a frente: um clique num ponto que é do jogo falso.
        antes = W.POINT(); U.GetCursorPos(C.byref(antes)); p = W.POINT(200, 700)
        for _ in range(400):
            if U.GetAncestor(U.WindowFromPoint(p), 2) == jogo: break
            time.sleep(0.01)
        else: raise AssertionError('por cima do jogo falso: ' + repr(titulo(U.GetAncestor(U.WindowFromPoint(p), 2))))
        U.SetCursorPos(p.x, p.y); U.mouse_event(2, 0, 0, 0, 0); U.mouse_event(4, 0, 0, 0, 0); time.sleep(0.05); U.SetCursorPos(antes.x, antes.y)
        rel['precisou_de_clique'] = True
        esperar(lambda: frente() == jogo, 6, 'o jogo na frente')
    time.sleep(9 if CONTROLE else 3)
    if CONTROLE: rel['comandos_jogando'] = apertos(); rel['video_jogando'] = lido()['video']
    c0, q0 = cpu(), time.perf_counter(); time.sleep(max(CALMA, 5)); rel['cpu_do_tungsten_com_o_jogo_ms_por_s'] = round((cpu() - c0) / (time.perf_counter() - q0), 2)
    gravando.set(); time.sleep(0.3)
    t0 = time.perf_counter(); U.PostMessageW(painel, 0x8000 + 10, 0, 0)
    esperar(lambda: frente() == painel, 8, 'o menu pelo guia'); rel['menu_sobe_ms'] = round((time.perf_counter() - t0) * 1000)
    time.sleep(2.5); rel['menu_fica'] = frente() == painel
    if CONTROLE: rel['comandos_com_o_menu'] = apertos(); rel['video_com_o_menu'] = lido()['video']; controle.K.SetEvent(aperto); time.sleep(.2)
    ImageGrab.grab().save(OUT / f'menu-{TEMA}.png')
    if CALMA: gravando.clear(); time.sleep(CALMA); gravando.set(); time.sleep(.1)
    t1 = time.perf_counter(); U.PostMessageW(painel, 0x8000 + 10, 0, 0)
    esperar(lambda: frente() == jogo, 8, 'o jogo de volta'); rel['volta_ao_jogo_ms'] = round((time.perf_counter() - t1) * 1000)
    if CONTROLE: rel['botao_que_fechou_o_menu'] = apertos(lambda: time.sleep(.4)); controle.K.ResetEvent(aperto); time.sleep(.3); rel['comandos_de_volta'] = apertos(); rel['video_de_volta'] = lido()['video']
    if CALMA: gravando.clear(); time.sleep(CALMA); gravando.set()
    time.sleep(0.6); gravando.clear(); time.sleep(0.1)
    fotos[:] = [(t, Image.frombuffer('RGB', (480, 270), b, 'raw', 'BGRX', 0, 1), f) for t, b, f in fotos]
    rel['maior_intervalo_entre_fotos_ms'] = round(max(b[0] - a[0] for a, b in zip(fotos, fotos[1:])) * 1000)
    sem = [round((t - t0) * 1000) for t, im, _ in fotos if sum(e_jogo(im.getpixel((x, y))) for x in (*range(24, 220, 14), *range(300, 480, 12)) for y in range(90, 160, 10)) < 30]
    rel['fotos'] = len(fotos); rel['fotos_sem_o_jogo_ms'] = sem
    rel['ordem'] = [(round((t - t0) * 1000), v) for t, v in ordem]
    rel['frente_e_topo'] = [(round((t - t0) * 1000), f) for i, (t, _, f) in enumerate(fotos) if i == 0 or f != fotos[i - 1][2]]
    x = [(round((t - t0) * 1000), faixa(im)) for t, im, f in fotos if t0 + 0.8 < t < t1]
    rel['posicoes_da_faixa_com_o_menu_aberto'] = len({round(v) for _, v in x if v is not None})
    for i, (t, im, f) in enumerate(fotos):
        if -60 < (t - t0) * 1000 < 900 or -60 < (t - t1) * 1000 < 900: im.save(OUT / f'f-{TEMA}-{i:03}-{round((t - t0) * 1000):+05}.png')
finally:
    parar.set()
    if 't0' in globals(): rel['menu_abre'] = hora(t0)
    if 't1' in globals(): rel['menu_fecha'] = hora(t1)
    if 'visto' in globals(): rel['jogo_visto'] = hora(visto)
    if CONTROLE: print('ultimo', lido(), file=sys.stderr)
    for w in janelas():
        if w[2] == 'Jogo falso': U.PostMessageW(w[0], 0x10, 0, 0)
    time.sleep(0.5)
    for w in janelas():
        if w[1] == app.pid and w[2] == 'Tungsten': U.PostMessageW(w[0], 0x10, 0, 0)
    # O jogo falso é deste teste: não sobra nenhum para o próximo.
    subprocess.run(['taskkill', '/F', '/IM', 'JogoFalso.exe'], capture_output=True)
    try: app.wait(timeout=10)
    except subprocess.TimeoutExpired: app.kill()
    for nome, valor in AVISOS.items():
        subprocess.run(['netsh', 'advfirewall', 'set', nome.lower() + 'profile', 'settings', 'inboundusernotification', 'disable' if valor == 'False' else 'enable'], stdout=subprocess.DEVNULL)
    rel['avisos_do_firewall_devolvidos'] = {k: v != 'False' for k, v in avisos().items()} == {k: v != 'False' for k, v in AVISOS.items()}
    sinal.kill(); rel['monitor_sem_sinal'] = [l.strip() for l in sinal.stdout.read().splitlines() if 'SEM SINAL' in l]
    log.close(); print(json.dumps(rel, ensure_ascii=False, indent=1))
