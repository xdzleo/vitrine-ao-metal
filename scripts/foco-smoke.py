"""O jogo na frente e em tela cheia: janelas descartáveis no lugar de jogos.

- JogoJanela: janela COM BORDA de 1280x720 que nasce SEM ativar (como um jogo
  aberto pela Steam, que o Windows não deixa tomar a frente).
- IntrusaCheia: janela de outro programa cobrindo a tela, que toma a frente.
- IntrusaAviso: um aviso pequeno de outro programa, que toma a frente.
Perfil separado (LOCALAPPDATA próprio). Nada de Steam, Xbox ou jogo real.
"""
import ctypes as C, ctypes.wintypes as W, json, os, subprocess, sys, time, winreg
from pathlib import Path

# Uso: python scripts/foco-smoke.py [vitrine.exe] [pasta de saída]. Toma a tela por ~40 s.
ROOT = Path(__file__).resolve().parents[1]
BIN = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'target/release/vitrine.exe'
OUT = Path(sys.argv[2]) if len(sys.argv) > 2 else ROOT / 'artifacts/foco-smoke'
OUT.mkdir(parents=True, exist_ok=True)
U = C.WinDLL('user32', use_last_error=True)
U.SetProcessDpiAwarenessContext(C.c_void_p(-4))
U.GetForegroundWindow.restype = W.HWND
U.GetAncestor.restype = W.HWND; U.GetAncestor.argtypes = [W.HWND, W.UINT]
U.IsIconic.argtypes = [W.HWND]
U.PostMessageW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
U.GetWindowThreadProcessId.argtypes = [W.HWND, C.POINTER(W.DWORD)]
U.GetWindowLongW.argtypes = [W.HWND, C.c_int]
U.GetWindowRect.argtypes = [W.HWND, C.POINTER(W.RECT)]
U.GetWindow.restype = W.HWND; U.GetWindow.argtypes = [W.HWND, W.UINT]
CB = C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
U.EnumWindows.argtypes = [CB, W.LPARAM]
U.GetWindowTextW.argtypes = [W.HWND, W.LPWSTR, C.c_int]
U.IsWindowVisible.argtypes = [W.HWND]

def janelas():
    achadas = []
    @CB
    def v(h, _):
        t = C.create_unicode_buffer(256); U.GetWindowTextW(h, t, 256); pid = W.DWORD()
        U.GetWindowThreadProcessId(h, C.byref(pid)); achadas.append((h, pid.value, t.value)); return True
    U.EnumWindows(v, 0); return achadas
def pid_de(h):
    p = W.DWORD(); U.GetWindowThreadProcessId(h, C.byref(p)); return p.value
def frente():
    return U.GetAncestor(U.GetForegroundWindow(), 2)
def titulo(h):
    t = C.create_unicode_buffer(256); U.GetWindowTextW(h, t, 256); return t.value
T0 = time.monotonic()
def esperar(cond, s=12, o_que=''):
    fim = time.monotonic() + s; visto = []
    while time.monotonic() < fim:
        v = cond()
        if v: return v
        t = titulo(frente()) or '(nada)'
        if not visto or visto[-1][1] != t: visto.append((round(time.monotonic() - T0, 2), t))
        time.sleep(0.05)
    raise AssertionError(f'esperando {o_que}; na frente: {titulo(frente())!r}; linha do tempo: {visto}')
def rect(h):
    r = W.RECT(); U.GetWindowRect(h, C.byref(r)); return (r.left, r.top, r.right, r.bottom)

fonte = OUT / 'Janela.cs'
fonte.write_text(r'''using System; using System.Drawing; using System.Windows.Forms; using System.Runtime.InteropServices;
class Janela : Form {
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr c);
  string modo;
  Janela(string m) { modo = m; Text = "Teste " + m; BackColor = Color.FromArgb(20, 31, 54); StartPosition = FormStartPosition.Manual;
    if (m == "JogoJanela") { FormBorderStyle = FormBorderStyle.Sizable; Bounds = new Rectangle(200, 200, 1280, 720); }
    else if (m == "IntrusaCheia") { FormBorderStyle = FormBorderStyle.None; Bounds = Screen.PrimaryScreen.Bounds; }
    else { FormBorderStyle = FormBorderStyle.FixedDialog; Bounds = new Rectangle(500, 400, 800, 400); }
    Paint += (a, b) => b.Graphics.DrawString(Text + " (janela de teste, nenhum programa real)", new Font("Segoe UI", 20), Brushes.White, 40, 40);
    var t = new Timer(); t.Interval = 90000; t.Tick += (a, b) => Close(); t.Start(); }
  // O jogo nasce sem ativar, como o que a Steam abre.
  protected override bool ShowWithoutActivation { get { return modo == "JogoJanela"; } }
  protected override void OnShown(EventArgs e) { base.OnShown(e);
    if (modo != "JogoJanela") { keybd_event(0x12, 0, 0, UIntPtr.Zero); keybd_event(0x12, 0, 2, UIntPtr.Zero); SetForegroundWindow(Handle); } }
  [STAThread] static void Main() { SetProcessDpiAwarenessContext(new IntPtr(-4));
    Application.Run(new Janela(System.IO.Path.GetFileNameWithoutExtension(Application.ExecutablePath))); }
}''', encoding='utf-8')
exes = {}
for nome in ['JogoJanela', 'IntrusaCheia', 'IntrusaAviso']:
    exes[nome] = OUT / f'{nome}.exe'
subprocess.run([r'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe', '/nologo', '/target:winexe',
                '/r:System.Windows.Forms.dll', '/r:System.Drawing.dll', '/out:' + str(exes['JogoJanela']), str(fonte)], check=True)
for nome in ['IntrusaCheia', 'IntrusaAviso']:
    exes[nome].write_bytes(exes['JogoJanela'].read_bytes())

log = (OUT / 'vitrine.log').open('w', encoding='utf-8')
env = dict(os.environ, LOCALAPPDATA=str(OUT / 'perfil'), VITRINE_SEM_ABERTURA='1')
app = subprocess.Popen([str(BIN), '--session-test-first', str(exes['JogoJanela'])], cwd=str(BIN.parent), env=env,
                       stdout=log, stderr=subprocess.STDOUT, creationflags=0x08000000)
filhos = []
relatorio = {}
import threading
LINHA = []
def amostrar():
    while not PARAR:
        t = titulo(frente()) or '(nada)'
        if not LINHA or LINHA[-1][1] != t: LINHA.append((round(time.monotonic() - T0, 2), t))
        time.sleep(0.01)
PARAR = False
threading.Thread(target=amostrar, daemon=True).start()
try:
    painel = esperar(lambda: next((w[0] for w in janelas() if w[1] == app.pid and w[2] == 'Tungsten'), None), 30, 'a dashboard')
    jogo = esperar(lambda: next((w[0] for w in janelas() if w[2] == 'Teste JogoJanela'), None), 20, 'a janela do jogo')
    t0 = time.perf_counter()
    esperar(lambda: frente() == jogo, 15, 'o jogo na frente (ele nasceu sem ativar)')
    relatorio['jogo_sem_ativar_ganha_a_frente_ms'] = round((time.perf_counter() - t0) * 1000)
    tela = (0, 0, U.GetSystemMetrics(0), U.GetSystemMetrics(1))
    esperar(lambda: rect(jogo) == tela and not (U.GetWindowLongW(jogo, -16) & 0x00C00000), 10, f'o jogo em tela cheia ({rect(jogo)} != {tela})')
    relatorio['janela_com_borda_vira_tela_cheia'] = rect(jogo)

    # Outro programa cobre a tela e toma a frente: o jogo volta, não a dashboard.
    filhos.append(subprocess.Popen([str(exes['IntrusaCheia'])]))
    intrusa = esperar(lambda: next((w[0] for w in janelas() if w[2] == 'Teste IntrusaCheia'), None), 10, 'a intrusa')
    esperar(lambda: frente() == intrusa, 5, 'a intrusa na frente')
    t0 = time.perf_counter()
    esperar(lambda: frente() == jogo, 8, 'o jogo de volta à frente da intrusa')
    relatorio['janela_estranha_perde_para_o_jogo_ms'] = round((time.perf_counter() - t0) * 1000)
    U.PostMessageW(intrusa, 0x10, 0, 0); time.sleep(0.5)

    # Um aviso de outro programa: apresentado pelo controle; fechado, o jogo volta.
    filhos.append(subprocess.Popen([str(exes['IntrusaAviso'])]))
    aviso = esperar(lambda: next((w[0] for w in janelas() if w[2] == 'Teste IntrusaAviso'), None), 10, 'o aviso')
    esperar(lambda: frente() in (aviso, painel), 5, 'o aviso (ou a dashboard que o apresenta) na frente')
    relatorio['aviso_na_frente'] = titulo(frente())
    time.sleep(1.5)
    U.PostMessageW(aviso, 0x10, 0, 0)
    t0 = time.perf_counter()
    esperar(lambda: frente() == jogo, 8, 'o jogo de volta depois do aviso fechar')
    relatorio['fechou_o_aviso_o_jogo_volta_ms'] = round((time.perf_counter() - t0) * 1000)

    # O botão do guia abre a dashboard (a pessoa pediu: ela fica) e o segundo volta ao jogo.
    U.PostMessageW(painel, 0x8000 + 10, 0, 0)
    esperar(lambda: frente() == painel, 6, 'a dashboard pelo guia')
    time.sleep(2.0)
    relatorio['guia_a_dashboard_fica'] = frente() == painel
    U.PostMessageW(painel, 0x8000 + 10, 0, 0)
    esperar(lambda: frente() == jogo, 6, 'o jogo pelo guia')
    relatorio['guia_volta_ao_jogo'] = True
    print(json.dumps(relatorio, ensure_ascii=False, indent=1))
finally:
    PARAR = True
    print('linha do tempo:', LINHA)
    for f in filhos:
        f.kill()
    for w in janelas():
        if w[2] == 'Teste JogoJanela': U.PostMessageW(w[0], 0x10, 0, 0)
    time.sleep(0.5)
    for w in janelas():
        if w[1] == app.pid and w[2] == 'Tungsten': U.PostMessageW(w[0], 0x10, 0, 0)
    try: app.wait(timeout=10)
    except Exception: app.kill()
    subprocess.run(['taskkill', '/F', '/IM', 'JogoJanela.exe'], capture_output=True)
    # A marca de DPI que a "tela cheia sempre" pôs no executável de teste sai.
    try:
        k = winreg.OpenKey(winreg.HKEY_CURRENT_USER, r'Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers', 0, winreg.KEY_ALL_ACCESS)
        for nome in exes.values():
            try: winreg.DeleteValue(k, str(nome))
            except FileNotFoundError: pass
    except FileNotFoundError: pass
