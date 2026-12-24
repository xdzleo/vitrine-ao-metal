"""Tortura da guarda da TV, contra a Vitrine instalada e o jogo aberto de verdade.

Mexe no mouse e abre janelas de verdade por cerca de um minuto. Não toca no jogo.
Uso: python -I tortura.py [mouse] [janelas] [win] [parado]
"""
import ctypes as C, ctypes.wintypes as W, json, subprocess, sys, time

u = C.WinDLL('user32', use_last_error=True)
k = C.WinDLL('kernel32', use_last_error=True)
u.SetProcessDpiAwarenessContext(C.c_void_p(-4))
u.GetForegroundWindow.restype = W.HWND
u.MonitorFromWindow.restype = W.HANDLE
u.MonitorFromWindow.argtypes = [W.HWND, W.DWORD]
u.MonitorFromPoint.restype = W.HANDLE
u.MonitorFromPoint.argtypes = [W.POINT, W.DWORD]

class MI(C.Structure):
    _fields_ = [('cb', W.DWORD), ('mon', W.RECT), ('work', W.RECT), ('flags', W.DWORD)]
class MOUSEINPUT(C.Structure):
    _fields_ = [('dx', W.LONG), ('dy', W.LONG), ('data', W.DWORD), ('flags', W.DWORD), ('time', W.DWORD), ('extra', C.c_void_p)]
class KEYBDINPUT(C.Structure):
    _fields_ = [('vk', W.WORD), ('scan', W.WORD), ('flags', W.DWORD), ('time', W.DWORD), ('extra', C.c_void_p)]
class U(C.Union):
    _fields_ = [('mi', MOUSEINPUT), ('ki', KEYBDINPUT)]
class INPUT(C.Structure):
    _fields_ = [('type', W.DWORD), ('u', U)]

def telas():
    achadas = []
    P = C.WINFUNCTYPE(W.BOOL, W.HANDLE, W.HDC, C.POINTER(W.RECT), W.LPARAM)
    def visita(h, dc, r, l):
        i = MI(); i.cb = C.sizeof(MI); u.GetMonitorInfoW(W.HANDLE(h), C.byref(i))
        achadas.append((h, (i.mon.left, i.mon.top, i.mon.right, i.mon.bottom), bool(i.flags & 1)))
        return True
    u.EnumDisplayMonitors(None, None, P(visita), 0)
    return achadas

def classe(h):
    b = C.create_unicode_buffer(80); u.GetClassNameW(W.HWND(h), b, 80); return b.value
def titulo(h):
    b = C.create_unicode_buffer(80); u.GetWindowTextW(W.HWND(h), b, 80); return b.value
def pid_de(h):
    p = W.DWORD(); u.GetWindowThreadProcessId(W.HWND(h), C.byref(p)); return p.value
def ret(h):
    r = W.RECT(); u.GetWindowRect(W.HWND(h), C.byref(r)); return (r.left, r.top, r.right, r.bottom)
def cursor():
    p = W.POINT(); u.GetCursorPos(C.byref(p)); return p.x, p.y
def dentro(p, r):
    return r[0] <= p[0] < r[2] and r[1] <= p[1] < r[3]
def janelas():
    achadas = []
    E = C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
    def visita(h, l):
        if u.IsWindowVisible(W.HWND(h)) and not u.IsIconic(W.HWND(h)): achadas.append(h)
        return True
    u.EnumWindows(E(visita), 0)
    return achadas
def mover(dx, dy):
    i = INPUT(); i.type = 0; i.u.mi = MOUSEINPUT(dx, dy, 0, 0x0001, 0, None)
    u.SendInput(1, C.byref(i), C.sizeof(INPUT))
def clique():
    for f in (0x0002, 0x0004):
        i = INPUT(); i.type = 0; i.u.mi = MOUSEINPUT(0, 0, 0, f, 0, None)
        u.SendInput(1, C.byref(i), C.sizeof(INPUT)); time.sleep(0.03)
def tecla(vk, sobe, marca=None):
    i = INPUT(); i.type = 1; i.u.ki = KEYBDINPUT(vk, 0, 2 if sobe else 0, 0, marca)
    u.SendInput(1, C.byref(i), C.sizeof(INPUT))

T = telas()
jogo = next((h for h in janelas() if classe(h) == 'UnrealWindow'), None)
tv = next(t for t in T if dentro((ret(jogo)[0] + 10, ret(jogo)[1] + 10), t[1])) if jogo else next(t for t in T if t[2])
outra = next(t for t in T if t[0] != tv[0])
TV, MON = tv[1], outra[1]
rel = {'tv': TV, 'monitor': MON, 'jogo': titulo(jogo) if jogo else None}
quais = sys.argv[1:] or ['parado', 'mouse', 'menu', 'janelas', 'win']

# O VIGIA DO JOGO: a janela dele mudou de estado (minimizou, saiu do topo, mudou de tamanho)?
# É o sinal, visto de fora, de que o jogo saiu da tela cheia e voltou: o "flicker".
import threading
vigia = {'mudancas': [], 'parar': False, 'fase': 'inicio', 'frentes': []}
def estado_do_jogo():
    return (bool(u.IsIconic(W.HWND(jogo))), ret(jogo), bool(u.GetWindowLongW(W.HWND(jogo), -20) & 8), bool(u.IsWindowVisible(W.HWND(jogo))))
def vigiar():
    antes = estado_do_jogo(); f0 = None; t0 = time.perf_counter()
    while not vigia['parar']:
        agora = estado_do_jogo()
        if agora != antes:
            vigia['mudancas'].append({'fase': vigia['fase'], 't': round(time.perf_counter() - t0, 2), 'minimizado': agora[0], 'ret': agora[1], 'topo': agora[2]})
            antes = agora
        f = u.GetForegroundWindow() or 0
        if f != f0:
            vigia['frentes'].append((vigia['fase'], round(time.perf_counter() - t0, 2), classe(f), titulo(f)[:24]))
            f0 = f
        time.sleep(0.003)
if jogo: threading.Thread(target=vigiar, daemon=True).start()
def fase(nome): vigia['fase'] = nome

def empurrar(vezes=400, passo=25):
    sentido = 1 if TV[0] >= MON[2] else -1
    n = 0
    for i in range(vezes):
        mover(sentido * passo, (i % 5) - 2); time.sleep(0.0007)
        n += dentro(cursor(), TV)
    return n
def ordem(h):
    js = janelas()
    return js.index(h) if h in js else -1

# Uma janela DESTE teste no monitor, clicada de verdade: o Windows passa a tratar este
# processo como o da pessoa, e o que ele abrir ganha a frente como se ela tivesse aberto.
u.CreateWindowExW.restype = W.HWND
u.CreateWindowExW.argtypes = [W.DWORD, W.LPCWSTR, W.LPCWSTR, W.DWORD, C.c_int, C.c_int, C.c_int, C.c_int, W.HWND, W.HANDLE, W.HANDLE, C.c_void_p]
# A janela vive numa thread só dela, que atende as mensagens o tempo todo: parada, o
# Windows a marcava como "não respondendo" e trocava a frente sozinho, sujando o teste.
minha = None
def dona():
    global minha
    minha = u.CreateWindowExW(0, 'STATIC', 'tortura', 0x10CF0000, MON[0] + 200, MON[1] + 200, 500, 300, None, None, None, None)
    m = W.MSG()
    while u.GetMessageW(C.byref(m), None, 0, 0) > 0: u.TranslateMessage(C.byref(m)); u.DispatchMessageW(C.byref(m))
threading.Thread(target=dona, daemon=True).start()
while not minha: time.sleep(0.01)
def bombear(seg=0.05): time.sleep(seg)
def pegar_frente():
    u.SetCursorPos(MON[0] + 450, MON[1] + 350); time.sleep(0.05); clique(); bombear(0.3)
    return (u.GetForegroundWindow() or 0) == minha
bombear(0.2)
frente = lambda: (classe(u.GetForegroundWindow() or 0), titulo(u.GetForegroundWindow() or 0)[:30])

def amostra(segundos):
    """Fração das amostras (1 ms) com o cursor dentro da TV."""
    fim = time.perf_counter() + segundos; n = dentro_tv = 0
    while time.perf_counter() < fim:
        n += 1; dentro_tv += dentro(cursor(), TV); time.sleep(0.001)
    return dentro_tv, n

if 'parado' in quais:
    # Ninguém mexe no mouse: se o cursor aparece na TV, é o jogo (ou alguém) puxando.
    rel['parado_frente'] = frente()
    rel['parado_na_tv'] = '%d de %d amostras' % amostra(3)

if 'mouse' in quais:
    fase('mouse'); rel['mouse_frente'] = frente()
    # A: empurrar o mouse para a TV, em passos pequenos e grandes.
    sentido = 1 if TV[0] >= MON[2] else -1
    for nome, passo, vezes in (('devagar', 7, 1500), ('rapido', 180, 600)):
        invadiu = 0; pior = 0
        for i in range(vezes):
            mover(sentido * passo, (i % 7) - 3)
            time.sleep(0.0007)
            p = cursor()
            if dentro(p, TV):
                invadiu += 1; pior = max(pior, abs(p[0] - (TV[0] if sentido > 0 else TV[2])))
        rel['mouse_empurrar_' + nome] = {'vezes_na_tv': invadiu, 'de': vezes, 'pior_px': pior}
    # B: pulo direto para o meio da TV (SetCursorPos não passa pelo gancho de mouse).
    tempos = []
    for i in range(60):
        u.SetCursorPos((TV[0] + TV[2]) // 2, (TV[1] + TV[3]) // 2)
        t0 = time.perf_counter()
        while dentro(cursor(), TV) and time.perf_counter() - t0 < 0.5: time.sleep(0.0005)
        tempos.append((time.perf_counter() - t0) * 1000)
        time.sleep(0.03)
    tempos.sort()
    rel['mouse_pulo_ms'] = {'mediana': round(tempos[len(tempos) // 2], 1), 'pior': round(tempos[-1], 1), 'preso_na_tv': sum(t >= 499 for t in tempos)}
    # C: clique com o cursor na TV chega a alguma janela de lá?
    u.SetCursorPos(MON[0] + 400, MON[1] + 400)

if 'menu' in quais:
    fase('menu')
    v = next((h for h in janelas() + [0] if h and classe(h) == 'vitrine'), None) or u.FindWindowW('vitrine', None)
    m = {'eu_na_frente': pegar_frente()}
    if v and jogo:
        for volta in range(3):
            antes = (ordem(v), ordem(jogo))
            u.PostMessageW(W.HWND(v), 0x8000 + 10, 0, 0)
            bombear(1.5)
            aberto = {'ordem_vitrine': ordem(v), 'ordem_jogo': ordem(jogo), 'vitrine_visivel': bool(u.IsWindowVisible(W.HWND(v))) and not u.IsIconic(W.HWND(v)),
                'vitrine_topo': bool(u.GetWindowLongW(W.HWND(v), -20) & 8), 'frente': frente(), 'mouse_na_tv': empurrar()}
            aberto['menu_por_cima'] = 0 <= aberto['ordem_vitrine'] < aberto['ordem_jogo']
            u.PostMessageW(W.HWND(v), 0x8000 + 10, 0, 0)
            bombear(1.5)
            fechado = {'ordem_vitrine': ordem(v), 'ordem_jogo': ordem(jogo), 'frente': frente(), 'mouse_na_tv': empurrar()}
            fechado['jogo_por_cima'] = 0 <= fechado['ordem_jogo'] < fechado['ordem_vitrine'] or fechado['ordem_vitrine'] < 0
            m['volta%d' % volta] = {'antes': antes, 'aberto': aberto, 'fechado': fechado}
    else:
        m['erro'] = 'sem vitrine ou sem jogo'
    rel['menu'] = m

if 'janelas' in quais:
    fase('janelas')
    rel['janelas_eu_na_frente'] = pegar_frente()
    testes = [
        ('notepad', ['notepad.exe']),
        ('cmd', ['cmd.exe', '/c', 'start', 'cmd.exe', '/k', 'title tortura-cmd']),
        ('mspaint', ['mspaint.exe']),
        ('explorer', ['explorer.exe', 'C:\\Windows']),
        ('calc', ['calc.exe']),
        ('charmap', ['charmap.exe']),
        ('notepad2', ['notepad.exe']),
    ]
    rel['janelas'] = {}
    for nome, cmd in testes:
        antes = set(janelas())
        t0 = time.perf_counter()
        pegar_frente()
        antes = set(janelas()); t0 = time.perf_counter()
        try: subprocess.Popen(cmd, creationflags=0x08000000 if cmd[0] != 'cmd.exe' else 0)
        except Exception as e:
            rel['janelas'][nome] = 'nao abriu: %s' % e; continue
        vistas = {}
        while time.perf_counter() - t0 < 3:
            agora = time.perf_counter() - t0
            for h in janelas():
                if h in antes: continue
                r = ret(h)
                if r[2] - r[0] < 120 or r[3] - r[1] < 80: continue
                c = classe(h)
                if c in ('IME', 'MSCTFIME UI', 'tooltips_class32', 'Windows.UI.Core.CoreWindow') or c.startswith('ShellHandwritingCanvas'): continue
                meio = ((r[0] + r[2]) // 2, (r[1] + r[3]) // 2)
                v = vistas.setdefault(h, {'classe': c, 'primeiro': round(agora * 1000), 'ms_na_tv': 0.0, 'ultima': None, 'visto': agora})
                if dentro(meio, TV): v['ms_na_tv'] += (agora - v['visto']) * 1000
                v['visto'] = agora; v['ultima'] = 'TV' if dentro(meio, TV) else 'monitor'
            time.sleep(0.004)
        rel['janelas'][nome] = [{'classe': v['classe'], 'apareceu_ms': v['primeiro'], 'ms_na_tv': round(v['ms_na_tv']), 'ficou_em': v['ultima'], 'frente': classe(u.GetForegroundWindow() or 0)} for v in vistas.values()] or 'nenhuma janela nova'
        # Fecha o que abriu.
        for h in vistas: u.PostMessageW(W.HWND(h), 0x0010, 0, 0)
        time.sleep(0.5)
    # D: uma janela comum posta de propósito na TV.
    antes = set(janelas())
    subprocess.Popen(['notepad.exe'])
    time.sleep(1.5)
    nova = [h for h in janelas() if h not in antes and classe(h) == 'Notepad']
    if nova:
        h = nova[0]
        u.SetWindowPos(W.HWND(h), None, TV[0] + 300, TV[1] + 300, 900, 600, 0x0014)
        t0 = time.perf_counter()
        while time.perf_counter() - t0 < 2:
            r = ret(h)
            if not dentro(((r[0] + r[2]) // 2, (r[1] + r[3]) // 2), TV): break
            time.sleep(0.002)
        rel['janela_posta_na_tv_saiu_em_ms'] = round((time.perf_counter() - t0) * 1000)
        u.ShowWindow(W.HWND(h), 3); time.sleep(0.3)
        u.SetWindowPos(W.HWND(h), None, TV[0] + 300, TV[1] + 300, 900, 600, 0x0014)
        time.sleep(1.2)
        r = ret(h)
        rel['janela_posta_de_novo'] = 'TV' if dentro(((r[0] + r[2]) // 2, (r[1] + r[3]) // 2), TV) else 'monitor'
        u.PostMessageW(W.HWND(h), 0x0010, 0, 0)

if 'win' in quais:
    fase('win')
    pegar_frente()
    # A marca faz o gancho da guarda tratar a tecla como se fosse do teclado de verdade.
    tecla(0x5B, False, 0x7E57); time.sleep(0.05); tecla(0x5B, True, 0x7E57)
    time.sleep(1.2)
    f = u.GetForegroundWindow() or 0
    r = ret(f)
    rel['win'] = {'frente': classe(f), 'titulo': titulo(f), 'onde': 'TV' if dentro(((r[0] + r[2]) // 2, (r[1] + r[3]) // 2), TV) else 'monitor', 'ret': r}
    tecla(0x1B, False); tecla(0x1B, True)
    time.sleep(0.6)
    rel['win_depois_do_esc'] = frente()

vigia['parar'] = True; time.sleep(0.05)
rel['jogo_mudou_de_estado'] = vigia['mudancas']
rel['trocas_de_frente'] = vigia['frentes']
u.PostMessageW(W.HWND(minha), 0x0010, 0, 0)
print(json.dumps(rel, indent=1, ensure_ascii=False))
