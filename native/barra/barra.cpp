// A barra de tarefas presa: roda DENTRO do explorer.exe, carregada pelo gancho
// WH_CALLWNDPROC que o Tungsten põe na thread da barra (ver src/barra_tarefas.rs).
//
// O PROBLEMA: escondida de fora (ShowWindow), a barra volta sozinha. O Explorer a mostra
// de novo quando o mouse encosta na borda, quando um programa pede atenção, quando se
// aperta a tecla Windows. De fora só dá para esconder de novo depois que ela já apareceu,
// e ela pisca por cima do jogo.
//
// AQUI ELA NEM CHEGA A APARECER: a janela da barra ganha um tratador (subclass) que tira o
// "mostrar" de toda mudança de posição antes de o Windows aplicá-la.
//
// AO SOLTAR, A BARRA FICA COMO O EXPLORER QUER, e não sempre à vista. O Explorer também
// esconde barras por conta própria: a de um monitor que saiu fica escondida, fora de
// qualquer tela e sem o conteúdo. Mostrar essas barras desmontadas deixava fantasmas à
// vista (16 numa máquina, em três dias). Por isso a
// guarda anota o último "mostra" ou "esconde" que alguém pediu enquanto ela segurava, e só
// mostra de novo a barra que devia estar à vista, numa tela que existe. Fora de toda tela,
// a guarda nem prende.
//
// NUNCA FICA PRESA SEM O TUNGSTEN: quem prende manda o próprio PID. A cada mudança de
// posição a guarda confere se esse processo ainda existe; se fechou ou caiu, ela se solta
// sozinha e devolve a barra. Nada é gravado: reiniciar o Explorer também desfaz tudo.
//
// SOLTA, A DLL SAI DA MEMÓRIA. O tratador pode ser chamado depois de o gancho sair, então cada
// guarda segura o módulo (`segurar_modulo`). Antes ele ficava preso até o Explorer reiniciar, e
// cada compilação somava uma cópia: um Explorer de quatro dias foi achado com 108. Agora a guarda
// solta larga o módulo, mas só depois que a thread da barra saiu do código daqui (`sair`):
// descarregar antes derrubaria o Explorer.
//
// UMA GUARDA SÓ. Quem prende manda soltar, antes, a de qualquer outra cópia (cada uma tem o seu
// tratador e não enxerga o das outras). Duas empilhadas deixavam a barra escondida depois de a
// nova soltar, enquanto o dono da antiga vivesse.
#include <windows.h>
#include <commctrl.h>

#pragma comment(lib, "comctl32.lib")
#pragma comment(lib, "user32.lib")

static const UINT_PTR ID = 0x7475'6E67;  // "tung"

static UINT msg_prender() {
    static UINT m = RegisterWindowMessageW(L"Tungsten.Barra.Prender");
    return m;
}
static UINT msg_soltar() {
    static UINT m = RegisterWindowMessageW(L"Tungsten.Barra.Soltar");
    return m;
}

static bool eh_barra(HWND hwnd) {
    wchar_t classe[32] = {};
    GetClassNameW(hwnd, classe, 32);
    return lstrcmpW(classe, L"Shell_TrayWnd") == 0 || lstrcmpW(classe, L"Shell_SecondaryTrayWnd") == 0;
}

// Uma referência a mais a este módulo, de quem chama.
static HMODULE segurar_modulo() {
    HMODULE m = nullptr;
    GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, reinterpret_cast<LPCWSTR>(&segurar_modulo), &m);
    return m;
}

// Quantas chamadas daqui estão em andamento (uma pode atender outra no meio).
static volatile LONG chamadas = 0;
struct Chamada {
    Chamada() { InterlockedIncrement(&chamadas); }
    ~Chamada() { InterlockedDecrement(&chamadas); }
};

struct Saida {
    HWND hwnd;
    HMODULE modulo;
};

// Numa thread à parte: espera a thread da barra sair deste código, e larga o módulo. A primeira
// resposta diz que ela voltou a atender mensagens; sem chamada em andamento, a segunda diz que até
// o fim da última função já passou. Na dúvida (a barra sumiu ou não responde), a DLL fica.
static DWORD WINAPI sair(LPVOID dado) {
    const Saida s = *static_cast<Saida*>(dado);
    HeapFree(GetProcessHeap(), 0, dado);
    auto respondeu = [&] {
        DWORD_PTR r = 0;
        return SendMessageTimeoutW(s.hwnd, WM_NULL, 0, 0, SMTO_NORMAL, 1000, &r) != 0;
    };
    for (int i = 0; i < 600; i++) {
        if (!IsWindow(s.hwnd)) return 0;
        if (respondeu() && InterlockedCompareExchange(&chamadas, 0, 0) == 0 && respondeu()) {
            FreeLibraryAndExitThread(s.modulo, 0);
        }
        Sleep(100);
    }
    return 0;
}

static void largar_modulo(HWND hwnd, HMODULE modulo) {
    auto* s = static_cast<Saida*>(HeapAlloc(GetProcessHeap(), 0, sizeof(Saida)));
    if (!s) return;
    *s = {hwnd, modulo};
    HANDLE t = CreateThread(nullptr, 0, sair, s, 0, nullptr);
    if (t) CloseHandle(t);
    else HeapFree(GetProcessHeap(), 0, s);
}

// Cada barra presa: quem a prendeu, e como ela deve ficar quando for solta.
struct Guarda {
    HANDLE dono;
    // O último pedido de alguém (o Explorer, quase sempre) enquanto a guarda segurava:
    // à vista ou escondida. Começa como a barra estava ao ser presa.
    bool a_vista;
    HMODULE modulo;
};

// A guarda está mexendo na barra ela mesma (escondendo ao prender): isso não é pedido de
// ninguém. Tudo aqui roda na thread da barra, então uma variável simples basta.
static bool mexendo = false;

static bool dono_vivo(HANDLE dono) {
    return dono && WaitForSingleObject(dono, 0) == WAIT_TIMEOUT;
}

// A barra está numa tela que existe? A de um monitor que saiu fica fora de todas, ou sem
// altura. A que se oculta sozinha sai quase inteira da tela, mas continua encostada numa
// borda e do comprimento dela. A mesma regra do lado do Tungsten: `tela_da_barra`.
static bool numa_tela(HWND hwnd) {
    RECT r{};
    if (!GetWindowRect(hwnd, &r) || r.right <= r.left || r.bottom <= r.top) return false;
    if (MonitorFromRect(&r, MONITOR_DEFAULTTONULL)) return true;
    MONITORINFO info{};
    info.cbSize = sizeof(info);
    if (!GetMonitorInfoW(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &info)) return false;
    const RECT& m = info.rcMonitor;
    const LONG folga = 8;
    if (r.right - r.left >= r.bottom - r.top) {
        return r.left == m.left && r.right == m.right && r.bottom >= m.top - folga && r.top <= m.bottom + folga;
    }
    return r.top == m.top && r.bottom == m.bottom && r.right >= m.left - folga && r.left <= m.right + folga;
}

static void soltar(HWND hwnd, Guarda* g);

static LRESULT CALLBACK tratador(HWND hwnd, UINT msg, WPARAM w, LPARAM l, UINT_PTR, DWORD_PTR dado) {
    Chamada chamada;
    auto* g = reinterpret_cast<Guarda*>(dado);
    if (msg == WM_WINDOWPOSCHANGING && l) {
        auto* pos = reinterpret_cast<WINDOWPOS*>(l);
        if (!mexendo) {
            if (pos->flags & SWP_SHOWWINDOW) g->a_vista = true;
            else if (pos->flags & SWP_HIDEWINDOW) g->a_vista = false;
        }
        // O Explorer responde primeiro e a guarda por último: ele também mexe nestes campos,
        // e desfaria o que fosse decidido antes dele.
        LRESULT r = DefSubclassProc(hwnd, msg, w, l);
        // Ele pode atender outras mensagens no meio, e uma delas soltar a barra: a guarda já não
        // existe, e a mudança passa como foi pedida.
        DWORD_PTR ainda = 0;
        if (!GetWindowSubclass(hwnd, tratador, ID, &ainda) || ainda != dado) return r;
        if (!dono_vivo(g->dono)) {
            // O Tungsten fechou ou caiu: esta mudança passa como foi pedida, e a guarda sai
            // logo depois dela, nunca no meio. w = 1: só se o dono ainda estiver morto quando
            // o aviso chegar, porque um Tungsten aberto de novo pode ter adotado a guarda.
            PostMessageW(hwnd, msg_soltar(), 1, 0);
            return r;
        }
        pos->flags &= ~SWP_SHOWWINDOW;
        if (IsWindowVisible(hwnd)) pos->flags |= SWP_HIDEWINDOW;
        return r;
    }
    if (msg == WM_SHOWWINDOW) {
        // l == 0: um ShowWindow direto (os outros valores vêm de um dono ou pai minimizando).
        if (l == 0 && !mexendo) g->a_vista = w != 0;
        if (w && dono_vivo(g->dono)) return 0;
    } else if (msg == WM_TIMER && w == ID) {
        // Sem esperar alguém mexer na barra: o Tungsten caiu, ela volta em até 1 s.
        if (!dono_vivo(g->dono)) soltar(hwnd, g);
        return 0;
    } else if (msg == WM_NCDESTROY) {
        // Sem janela não há como saber quando a thread saiu daqui: o módulo fica.
        KillTimer(hwnd, ID);
        RemoveWindowSubclass(hwnd, tratador, ID);
        if (g->dono) CloseHandle(g->dono);
        HeapFree(GetProcessHeap(), 0, g);
    } else if (msg == msg_soltar()) {
        // w == 0: o Tungsten pediu. w == 1: a própria guarda viu o dono morto.
        if (w == 0 || !dono_vivo(g->dono)) soltar(hwnd, g);
        return 1;
    }
    return DefSubclassProc(hwnd, msg, w, l);
}

static void soltar(HWND hwnd, Guarda* g) {
    KillTimer(hwnd, ID);
    RemoveWindowSubclass(hwnd, tratador, ID);
    const bool mostrar = g->a_vista && !IsWindowVisible(hwnd) && numa_tela(hwnd);
    const HMODULE modulo = g->modulo;
    if (g->dono) CloseHandle(g->dono);
    HeapFree(GetProcessHeap(), 0, g);
    if (mostrar) ShowWindow(hwnd, SW_SHOWNA);
    largar_modulo(hwnd, modulo);
}

static void esconder(HWND hwnd) {
    if (IsWindowVisible(hwnd)) {
        mexendo = true;
        ShowWindow(hwnd, SW_HIDE);
        mexendo = false;
    }
}

static void prender(HWND hwnd, DWORD pid) {
    DWORD_PTR atual = 0;
    if (GetWindowSubclass(hwnd, tratador, ID, &atual)) {
        // Já presa. Se quem prendeu caiu e o Tungsten voltou antes de o relógio soltar a
        // barra (até 1 s), o novo adota a guarda; senão ela soltaria a barra por cima do
        // jogo logo depois, e o Tungsten, que a viu escondida, não pediria de novo.
        auto* g = reinterpret_cast<Guarda*>(atual);
        if (g && !dono_vivo(g->dono)) {
            if (HANDLE novo = OpenProcess(SYNCHRONIZE, FALSE, pid)) {
                if (g->dono) CloseHandle(g->dono);
                g->dono = novo;
                esconder(hwnd);
            }
        }
        return;
    }
    // A guarda de outra cópia sai, e devolve a barra como o Explorer a queria. Só um tratador
    // nosso responde 1; o limite é para nunca prender o Explorer aqui.
    for (int i = 0; i < 256 && SendMessageW(hwnd, msg_soltar(), 0, 0) == 1; i++) {}
    // A barra de um monitor que saiu é do Explorer, e fica como ele deixou.
    if (!numa_tela(hwnd)) return;
    HANDLE dono = OpenProcess(SYNCHRONIZE, FALSE, pid);
    if (!dono) return;
    auto* g = static_cast<Guarda*>(HeapAlloc(GetProcessHeap(), HEAP_ZERO_MEMORY, sizeof(Guarda)));
    if (!g) {
        CloseHandle(dono);
        return;
    }
    g->dono = dono;
    g->a_vista = IsWindowVisible(hwnd) != FALSE;
    g->modulo = segurar_modulo();
    if (!g->modulo || !SetWindowSubclass(hwnd, tratador, ID, reinterpret_cast<DWORD_PTR>(g))) {
        // O gancho em andamento segura o módulo: largar aqui não descarrega.
        if (g->modulo) FreeLibrary(g->modulo);
        CloseHandle(dono);
        HeapFree(GetProcessHeap(), 0, g);
        return;
    }
    SetTimer(hwnd, ID, 1000, nullptr);
    esconder(hwnd);
}

// O gancho: só olha as duas mensagens do Tungsten, enviadas à janela da barra.
extern "C" __declspec(dllexport) LRESULT CALLBACK TungstenBarraGancho(int codigo, WPARAM w, LPARAM l) {
    Chamada chamada;
    if (codigo == HC_ACTION && l) {
        auto* m = reinterpret_cast<CWPSTRUCT*>(l);
        if (m->message == msg_prender() && eh_barra(m->hwnd)) {
            prender(m->hwnd, static_cast<DWORD>(m->wParam));
        }
    }
    return CallNextHookEx(nullptr, codigo, w, l);
}

BOOL WINAPI DllMain(HINSTANCE, DWORD, LPVOID) { return TRUE; }
