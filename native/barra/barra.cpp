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
// NUNCA FICA PRESA SEM O TUNGSTEN: quem prende manda o próprio PID. A cada mudança de
// posição a guarda confere se esse processo ainda existe; se fechou ou caiu, ela se solta
// sozinha e devolve a barra. Nada é gravado: reiniciar o Explorer também desfaz tudo.
//
// O módulo fica preso na memória do Explorer (GET_MODULE_HANDLE_EX_FLAG_PIN): o tratador
// pode ser chamado depois de o gancho sair, e descarregar o código dele derrubaria o
// Explorer. Por isso o Tungsten carrega uma cópia com o nome do conteúdo, e uma versão
// nova nunca precisa substituir o arquivo em uso.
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

static void prender_modulo() {
    HMODULE m = nullptr;
    GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
                       reinterpret_cast<LPCWSTR>(&prender_modulo), &m);
}

static bool dono_vivo(HANDLE dono) {
    return dono && WaitForSingleObject(dono, 0) == WAIT_TIMEOUT;
}

static void soltar(HWND hwnd, HANDLE dono, bool mostrar);

static LRESULT CALLBACK tratador(HWND hwnd, UINT msg, WPARAM w, LPARAM l, UINT_PTR, DWORD_PTR dado) {
    HANDLE dono = reinterpret_cast<HANDLE>(dado);
    if (msg == WM_WINDOWPOSCHANGING && l) {
        if (!dono_vivo(dono)) {
            // O Tungsten fechou ou caiu: a barra volta, e a guarda sai do caminho.
            LRESULT r = DefSubclassProc(hwnd, msg, w, l);
            soltar(hwnd, dono, true);
            return r;
        }
        // O Explorer responde primeiro e a guarda por último: ele também mexe nestes campos,
        // e desfaria o que fosse decidido antes dele.
        LRESULT r = DefSubclassProc(hwnd, msg, w, l);
        auto* pos = reinterpret_cast<WINDOWPOS*>(l);
        pos->flags &= ~SWP_SHOWWINDOW;
        if (IsWindowVisible(hwnd)) pos->flags |= SWP_HIDEWINDOW;
        return r;
    } else if (msg == WM_TIMER && w == ID) {
        // Sem esperar alguém mexer na barra: o Tungsten caiu, ela volta em até 1 s.
        if (!dono_vivo(dono)) soltar(hwnd, dono, true);
        return 0;
    } else if (msg == WM_SHOWWINDOW && w && dono_vivo(dono)) {
        return 0;
    } else if (msg == WM_NCDESTROY) {
        KillTimer(hwnd, ID);
        RemoveWindowSubclass(hwnd, tratador, ID);
        if (dono) CloseHandle(dono);
    } else if (msg == msg_soltar()) {
        soltar(hwnd, dono, true);
        return 1;
    }
    return DefSubclassProc(hwnd, msg, w, l);
}

static void soltar(HWND hwnd, HANDLE dono, bool mostrar) {
    KillTimer(hwnd, ID);
    RemoveWindowSubclass(hwnd, tratador, ID);
    if (dono) CloseHandle(dono);
    if (mostrar && !IsWindowVisible(hwnd)) ShowWindow(hwnd, SW_SHOWNA);
}

static void prender(HWND hwnd, DWORD pid) {
    DWORD_PTR atual = 0;
    if (GetWindowSubclass(hwnd, tratador, ID, &atual)) return;  // já presa
    HANDLE dono = OpenProcess(SYNCHRONIZE, FALSE, pid);
    if (!dono) return;
    prender_modulo();
    if (!SetWindowSubclass(hwnd, tratador, ID, reinterpret_cast<DWORD_PTR>(dono))) {
        CloseHandle(dono);
        return;
    }
    SetTimer(hwnd, ID, 1000, nullptr);
    if (IsWindowVisible(hwnd)) ShowWindow(hwnd, SW_HIDE);
}

// O gancho: só olha as duas mensagens do Tungsten, enviadas à janela da barra.
extern "C" __declspec(dllexport) LRESULT CALLBACK TungstenBarraGancho(int codigo, WPARAM w, LPARAM l) {
    if (codigo == HC_ACTION && l) {
        auto* m = reinterpret_cast<CWPSTRUCT*>(l);
        if (m->message == msg_prender() && eh_barra(m->hwnd)) {
            prender(m->hwnd, static_cast<DWORD>(m->wParam));
        }
    }
    return CallNextHookEx(nullptr, codigo, w, l);
}

BOOL WINAPI DllMain(HINSTANCE, DWORD, LPVOID) { return TRUE; }
