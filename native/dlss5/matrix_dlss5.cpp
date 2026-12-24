// O DLSS 5 do jogo aberto, ajustado pelo menu rápido do Matrix, NA HORA.
//
// Os mods do DLSS 5 (RenoDX, Uplift) leem o ReShade.ini só quando o jogo abre, e cada um dá um
// nome às suas chaves. Mas todos entregam os mesmos parâmetros ("DLSSNR.Intensity" e companhia)
// à mesma DLL da NVIDIA, a nvngx_dlssnr.dll, a cada quadro. É ali que esta DLL troca o valor.
//
// Entra como add-on do ReShade (.addon64) ou, onde o DLSS 5 vem do OptiScaler, como plugin dele
// (.asi), só em jogo que já tem DLSS 5. FICA DORMINDO: até o Matrix abrir o submenu não há gancho
// nenhum, só uma thread parada num evento.
//
// NOS JOGOS DE 32 BITS o DLSS 5 roda num programa à parte, de 64 bits (o ajudante do Uplift). Ali
// ela trabalha em duas: a de 32 bits (.addon32), no jogo, liga e desliga; a de 64, que o Matrix
// carrega no ajudante, troca os valores.
#include <windows.h>
#include <psapi.h>
#include <cmath>
#include <cstdlib>
#include <cstring>
#include <cwchar>
#include <MinHook.h>
#include "placa.h"

extern "C" __declspec(dllexport) const char* NAME = "Matrix: DLSS 5 no menu rapido";
extern "C" __declspec(dllexport) const char* DESCRIPTION = "Deixa o menu rapido do Matrix ajustar o DLSS 5 com o jogo aberto.";

// A ordem é a de `VIVOS`, em src/dlss5.rs.
static const char* const NOMES[NIVEIS] = {
    "DLSSNR.Intensity", "DLSSNR.LocalStructureStrength", "DLSSNR.SkinStructureStrength", "DLSSNR.LocalToneStrength",
    "DLSSNR.GlobalToneStrength", "DLSSNR.UseAutoMask", "DLSSNR.Style", "DLSSNR.UICorrection", "DLSSNR.Hint.Render.Preset",
};

// A interface pública da NVIDIA (nvsdk_ngx_params.h): a ordem das declarações faz a tabela virtual.
struct Parametros {
    virtual void Set(const char*, unsigned long long) = 0;
    virtual void Set(const char*, float) = 0;
    virtual void Set(const char*, double) = 0;
    virtual void Set(const char*, unsigned int) = 0;
    virtual void Set(const char*, int) = 0;
    virtual void Set(const char*, struct ID3D11Resource*) = 0;
    virtual void Set(const char*, struct ID3D12Resource*) = 0;
    virtual void Set(const char*, void*) = 0;
    virtual int Get(const char*, unsigned long long*) const = 0;
    virtual int Get(const char*, float*) const = 0;
    virtual int Get(const char*, double*) const = 0;
    virtual int Get(const char*, unsigned int*) const = 0;
    virtual int Get(const char*, int*) const = 0;
    virtual int Get(const char*, struct ID3D11Resource**) const = 0;
    virtual int Get(const char*, struct ID3D12Resource**) const = 0;
    virtual int Get(const char*, void**) const = 0;
    virtual void Reset() = 0;
};
// O MSVC põe as sobrecargas na tabela de trás para a frente: void*, D3D12, D3D11, int, unsigned, double, float, u64.
enum { POS_INT = 3, POS_UINT = 4, POS_FLOAT = 6 };

static Placa* g_placa;
static HANDLE g_evento;
static HMODULE g_eu;

using SetF = void (*)(void*, const char*, float);
using SetI = void (*)(void*, const char*, int);
using SetU = void (*)(void*, const char*, unsigned int);
static SetF g_setf;
static SetI g_seti;
static SetU g_setu;
static void** g_tabela;

static bool por_na_tabela(void** onde, void* novo) {
    DWORD antes;
    if (!VirtualProtect(onde, sizeof(void*), PAGE_READWRITE, &antes)) return false;
    InterlockedExchangePointer(onde, novo);
    VirtualProtect(onde, sizeof(void*), antes, &antes);
    return true;
}

#ifdef _WIN64
static int qual(const char* nome) {
    if (!nome || strncmp(nome, "DLSSNR.", 7) != 0) return -1;
    for (int i = 0; i < NIVEIS; ++i) if (strcmp(nome + 7, NOMES[i] + 7) == 0) return i;
    return -1;
}

static bool igual(float a, float b) { return fabsf(a - b) < 1e-4f; }

// Pedido feito antes de o mod mandar o primeiro valor (o jogo parado atrás do menu): o `base` vem
// como NaN, e o primeiro valor que chegar é ele.
static void esperava(Nivel& n, float v) { if (n.ligado && n.base != n.base) n.base = v; }

/* A TROCA. Só o valor que o mod tinha quando a pessoa mexeu (`base`) é trocado. Se ela mexer
 * depois no menu do próprio mod, o valor chega diferente e passa direto: manda quem mexeu por
 * último. E uma segunda passada com força própria também fica como está. */
static float trocar(int i, float v, uint32_t tipo) {
    Nivel& n = g_placa->niveis[i];
    n.visto = v;
    n.tipo = tipo;
    esperava(n, v);
    return n.ligado && igual(v, n.base) ? n.pedido : v;
}

static void meu_setf(void* p, const char* nome, float v) { const int i = qual(nome); g_setf(p, nome, i < 0 ? v : trocar(i, v, 1)); }
static void meu_seti(void* p, const char* nome, int v) { const int i = qual(nome); g_seti(p, nome, i < 0 ? v : (int)lroundf(trocar(i, (float)v, 2))); }
static void meu_setu(void* p, const char* nome, unsigned int v) {
    const int i = qual(nome);
    g_setu(p, nome, i < 0 ? v : (unsigned int)lroundf(fmaxf(trocar(i, (float)v, 3), 0.0f)));
}

static SRWLOCK g_trava = SRWLOCK_INIT;

static void ligar_na_tabela(Parametros* p) {
    void** t = *reinterpret_cast<void***>(p);
    if (t == g_tabela) return;
    AcquireSRWLockExclusive(&g_trava);
    // Uma tabela só: a do primeiro mod visto. Outra implementação no mesmo jogo segue sem troca.
    if (!g_tabela) {
        g_setf = reinterpret_cast<SetF>(t[POS_FLOAT]);
        g_seti = reinterpret_cast<SetI>(t[POS_INT]);
        g_setu = reinterpret_cast<SetU>(t[POS_UINT]);
        g_tabela = t;
        por_na_tabela(&t[POS_FLOAT], reinterpret_cast<void*>(&meu_setf));
        por_na_tabela(&t[POS_INT], reinterpret_cast<void*>(&meu_seti));
        por_na_tabela(&t[POS_UINT], reinterpret_cast<void*>(&meu_setu));
    }
    ReleaseSRWLockExclusive(&g_trava);
}

/* No quadro: conta que o DLSS 5 rodou e acerta o valor de quem só o define uma vez. O tipo é o
 * que o mod usou; sem ele, o do parâmetro (forças são float, o resto é inteiro). */
static void no_quadro(const Parametros* c) {
    if (!c) return;
    Parametros* p = const_cast<Parametros*>(c);
    ligar_na_tabela(p);
    InterlockedIncrement64(reinterpret_cast<volatile LONG64*>(&g_placa->quadros));
    g_placa->ultimo = GetTickCount64();
    if (*reinterpret_cast<void***>(p) != g_tabela) return;
    for (int i = 0; i < NIVEIS; ++i) {
        Nivel& n = g_placa->niveis[i];
        const uint32_t tipo = n.tipo ? n.tipo : (i < 5 ? 1u : 3u);
        if (tipo == 1) {
            float v;
            if (p->Get(NOMES[i], &v) != 1) continue;
            if (!n.tipo) { n.visto = v; n.tipo = 1; }
            esperava(n, v);
            if (n.ligado && igual(v, n.base) && !igual(v, n.pedido)) g_setf(p, NOMES[i], n.pedido);
        } else {
            int v;
            if (p->Get(NOMES[i], &v) != 1) continue;
            if (!n.tipo) { n.visto = (float)v; n.tipo = tipo; }
            esperava(n, (float)v);
            if (n.ligado && igual((float)v, n.base) && !igual((float)v, n.pedido)) {
                if (tipo == 2) g_seti(p, NOMES[i], (int)lroundf(n.pedido));
                else g_setu(p, NOMES[i], (unsigned int)lroundf(fmaxf(n.pedido, 0.0f)));
            }
        }
    }
}

using Avaliar = int (*)(void*, const void*, const Parametros*, void*);
static Avaliar g_d3d12, g_d3d11, g_vulkan;
static int meu_d3d12(void* l, const void* h, const Parametros* p, void* c) { no_quadro(p); return g_d3d12(l, h, p, c); }
static int meu_d3d11(void* l, const void* h, const Parametros* p, void* c) { no_quadro(p); return g_d3d11(l, h, p, c); }
static int meu_vulkan(void* l, const void* h, const Parametros* p, void* c) { no_quadro(p); return g_vulkan(l, h, p, c); }

static uint32_t acordar() {
    static bool pronta = false;
    if (pronta) return 1;
    const HMODULE nr = GetModuleHandleW(L"nvngx_dlssnr.dll");
    if (!nr) return 2;
    const MH_STATUS s = MH_Initialize();
    if (s != MH_OK && s != MH_ERROR_ALREADY_INITIALIZED) return 3;
    struct { const char* nome; void* meu; void** orig; } alvos[] = {
        {"NVSDK_NGX_D3D12_EvaluateFeature", reinterpret_cast<void*>(&meu_d3d12), reinterpret_cast<void**>(&g_d3d12)},
        {"NVSDK_NGX_D3D11_EvaluateFeature", reinterpret_cast<void*>(&meu_d3d11), reinterpret_cast<void**>(&g_d3d11)},
        {"NVSDK_NGX_VULKAN_EvaluateFeature", reinterpret_cast<void*>(&meu_vulkan), reinterpret_cast<void**>(&g_vulkan)},
    };
    int postos = 0;
    for (auto& a : alvos) {
        void* f = reinterpret_cast<void*>(GetProcAddress(nr, a.nome));
        if (f && MH_CreateHook(f, a.meu, a.orig) == MH_OK && MH_EnableHook(f) == MH_OK) ++postos;
    }
    if (!postos) return 3;
    // A DLL da NVIDIA não pode sair da memória com o gancho nela.
    HMODULE m;
    GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_PIN, L"nvngx_dlssnr.dll", &m);
    pronta = true;
    return 1;
}
#else
// No jogo de 32 bits não há DLL da NVIDIA: ela está no ajudante.
static uint32_t acordar() { return 2; }
#endif

/* LIGAR E DESLIGAR. O mod olha a tecla dele (F6) a cada quadro com GetAsyncKeyState, e os mais
 * novos só com a janela do jogo na frente. A troca é só na tabela de importação DELE e só enquanto
 * há um toque pedido: o jogo não vê tecla nenhuma, e funciona com o menu na frente. */
static bool toque_pedido() { return g_placa && g_placa->tecla_feita != g_placa->tecla_seq; }
static HWND g_janela;
static SHORT WINAPI minha_tecla(int vk) {
    if (toque_pedido() && (uint32_t)vk == g_placa->tecla) {
        g_placa->tecla_feita = g_placa->tecla_seq;
        return (SHORT)0x8001;
    }
    return GetAsyncKeyState(vk);
}
static HWND WINAPI minha_frente() { return toque_pedido() && g_janela ? g_janela : GetForegroundWindow(); }

// A maior janela do jogo.
static BOOL CALLBACK olhar_janela(HWND w, LPARAM area) {
    DWORD pid = 0;
    RECT r;
    GetWindowThreadProcessId(w, &pid);
    if (pid != GetCurrentProcessId() || !IsWindowVisible(w) || !GetWindowRect(w, &r)) return TRUE;
    const LONGLONG a = (LONGLONG)(r.right - r.left) * (r.bottom - r.top);
    if (a > *reinterpret_cast<LONGLONG*>(area)) { *reinterpret_cast<LONGLONG*>(area) = a; g_janela = w; }
    return TRUE;
}

static void trocar_tecla_em(HMODULE m) {
    auto base = reinterpret_cast<BYTE*>(m);
    auto nt = reinterpret_cast<IMAGE_NT_HEADERS*>(base + reinterpret_cast<IMAGE_DOS_HEADER*>(base)->e_lfanew);
    const DWORD rva = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT].VirtualAddress;
    if (!rva) return;
    for (auto d = reinterpret_cast<IMAGE_IMPORT_DESCRIPTOR*>(base + rva); d->Name; ++d) {
        if (!d->OriginalFirstThunk) continue;
        auto nomes = reinterpret_cast<IMAGE_THUNK_DATA*>(base + d->OriginalFirstThunk);
        auto alvos = reinterpret_cast<IMAGE_THUNK_DATA*>(base + d->FirstThunk);
        for (; nomes->u1.AddressOfData; ++nomes, ++alvos) {
            if (IMAGE_SNAP_BY_ORDINAL(nomes->u1.Ordinal)) continue;
            auto n = reinterpret_cast<IMAGE_IMPORT_BY_NAME*>(base + nomes->u1.AddressOfData);
            void* novo = strcmp(n->Name, "GetAsyncKeyState") == 0 ? reinterpret_cast<void*>(&minha_tecla)
                : strcmp(n->Name, "GetForegroundWindow") == 0 ? reinterpret_cast<void*>(&minha_frente) : nullptr;
            auto onde = reinterpret_cast<void**>(&alvos->u1.Function);
            if (novo && *onde != novo) por_na_tabela(onde, novo);
        }
    }
}

static void trocar_tecla() {
    LONGLONG area = 0;
    EnumWindows(olhar_janela, reinterpret_cast<LPARAM>(&area));
    HMODULE v[1024];
    DWORD bytes = 0;
    if (!EnumProcessModules(GetCurrentProcess(), v, sizeof v, &bytes)) return;
    const DWORD n = min(bytes, (DWORD)sizeof v) / sizeof(HMODULE);
    for (DWORD i = 0; i < n; ++i) {
        wchar_t c[MAX_PATH];
        if (v[i] == g_eu || !GetModuleFileNameW(v[i], c, MAX_PATH)) continue;
        const size_t l = wcslen(c);
        if (l > 8 && (_wcsicmp(c + l - 8, L".addon64") == 0 || _wcsicmp(c + l - 8, L".addon32") == 0)) trocar_tecla_em(v[i]);
    }
}

/* O UPLIFT ABRE SEMPRE DESLIGADO, e de propósito: ligado desde o primeiro quadro, ele acorda a
 * NVIDIA antes do jogo, e há jogo que então esconde o DLSS do menu dele (Lies of P). Ele relê o
 * `[Uplift] Enabled` a cada segundo pela configuração do ReShade, feito para programas como este.
 * Quem deixou ligado na última vez (`MatrixLigado`) o tem de volta quando o jogo já se arrumou. */
static HMODULE g_reshade;
static bool config(const char* chave, bool& v) {
    static auto f = reinterpret_cast<bool (*)(void*, void*, const char*, const char*, char*, size_t*)>(GetProcAddress(g_reshade, "ReShadeGetConfigValue"));
    char t[16] = {};
    size_t n = sizeof t - 1;
    if (!f || !f(nullptr, nullptr, "Uplift", chave, t, &n)) return false;
    v = atof(t) != 0.0 || _stricmp(t, "true") == 0;
    return true;
}
static void por_config(const char* chave, bool v) {
    static auto f = reinterpret_cast<void (*)(void*, void*, const char*, const char*, const char*)>(GetProcAddress(g_reshade, "ReShadeSetConfigValue"));
    if (f) f(nullptr, nullptr, "Uplift", chave, v ? "1" : "0");
}
static bool g_religar, g_sem_dlss;
static ULONGLONG g_abriu, g_ngx;

// O DLSS do jogo já acordou há um tempo; o jogo que não tem, passa de 45 s aberto. Onde se sabe que
// não há DLSS para atrapalhar (`MatrixSemDlss`, posto por quem instalou), não se espera.
static bool jogo_arrumado() {
    const ULONGLONG agora = GetTickCount64();
    if (g_sem_dlss) return agora - g_abriu > 3000;
    if (!g_ngx && (GetModuleHandleW(L"_nvngx.dll") || GetModuleHandleW(L"nvngx_dlss.dll"))) g_ngx = agora;
    return (g_ngx && agora - g_ngx > 8000 && agora - g_abriu > 20000) || agora - g_abriu > 45000;
}

static void uplift() {
    if (!g_reshade) return;
    bool v = false;
    if (g_placa->tecla_feita != g_placa->tecla_seq && g_placa->tecla >= PEDE_UPLIFT) {
        const bool liga = g_placa->tecla & 1;
        g_religar = false;
        por_config("Enabled", liga);
        por_config("MatrixLigado", liga);
        if (!liga && config("StartEnabled", v) && v) por_config("StartEnabled", false);
        g_placa->mod_ligado = liga ? 2 : 1;
        g_placa->tecla_feita = g_placa->tecla_seq;
    } else if (g_religar && jogo_arrumado()) {
        g_religar = false;
        por_config("Enabled", true);
    }
    if (config("Enabled", v)) g_placa->mod_ligado = v ? 2 : 1;
}

static DWORD WINAPI vigia(void*) {
    for (;;) {
        WaitForSingleObject(g_evento, g_religar ? 1000 : INFINITE);
        if (g_placa->armar) g_placa->estado = acordar();
        uplift();
        if (g_placa->tecla_feita != g_placa->tecla_seq) trocar_tecla();
    }
}

static bool abrir_placa() {
    if (g_placa) return true;
    wchar_t nome[64];
    swprintf_s(nome, L"Local\\MatrixDlss5-%lu", GetCurrentProcessId());
    const HANDLE m = CreateFileMappingW(INVALID_HANDLE_VALUE, nullptr, PAGE_READWRITE, 0, sizeof(Placa), nome);
    if (!m) return false;
    auto p = static_cast<Placa*>(MapViewOfFile(m, FILE_MAP_ALL_ACCESS, 0, 0, sizeof(Placa)));
    wcscat_s(nome, L"-ev");
    g_evento = CreateEventW(nullptr, FALSE, FALSE, nome);
    if (!p || !g_evento) return false;
    p->versao = PLACA_VERSAO;
    MemoryBarrier();
    p->magia = PLACA_MAGIA;
    g_placa = p;
    const HANDLE t = CreateThread(nullptr, 0, vigia, nullptr, 0, nullptr);
    if (t) CloseHandle(t);
    return t != nullptr;
}

// O ReShade carrega e descarrega os add-ons com o dispositivo; os ganchos não podem ir junto: a DLL fica.
extern "C" __declspec(dllexport) bool AddonInit(HMODULE eu, HMODULE reshade) {
    auto registrar = reinterpret_cast<bool (*)(void*, uint32_t)>(GetProcAddress(reshade, "ReShadeRegisterAddon"));
    if (!registrar || !registrar(eu, 11)) return false;
    HMODULE m;
    GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_PIN | GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, reinterpret_cast<LPCWSTR>(&AddonInit), &m);
    if (!g_placa) {
        bool quer = false, sozinho = false, sem = false;
        // No Vulkan o ReShade pode sair e voltar com o jogo; a configuração se lê por ele.
        GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_PIN | GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, reinterpret_cast<LPCWSTR>(reshade), &m);
        g_reshade = reshade;
        g_sem_dlss = config("MatrixSemDlss", sem) && sem;
        g_abriu = GetTickCount64();
        g_religar = config("MatrixLigado", quer) && quer && !(config("StartEnabled", sozinho) && sozinho);
    }
    abrir_placa();
    return true;
}
extern "C" __declspec(dllexport) void AddonUninit(HMODULE eu, HMODULE reshade) {
    if (auto f = reinterpret_cast<void (*)(void*)>(GetProcAddress(reshade, "ReShadeUnregisterAddon"))) f(eu);
}

// O OptiScaler só carrega o .asi, sem chamar função nenhuma, e no ajudante quem a carrega é o
// Matrix: nos dois ela começa por conta própria.
static bool sozinha(HMODULE m) {
    wchar_t c[MAX_PATH];
    DWORD n = GetModuleFileNameW(m, c, MAX_PATH);
    if (n > 4 && n < MAX_PATH && _wcsicmp(c + n - 4, L".asi") == 0) return true;
    n = GetModuleFileNameW(nullptr, c, MAX_PATH);
    const wchar_t* nome = n < MAX_PATH ? wcsrchr(c, L'\\') : nullptr;
    return nome && _wcsicmp(nome + 1, L"gitc-uplift-helper64.exe") == 0;
}

BOOL WINAPI DllMain(HMODULE m, DWORD porque, void*) {
    if (porque != DLL_PROCESS_ATTACH) return TRUE;
    g_eu = m;
    DisableThreadLibraryCalls(m);
    if (sozinha(m)) {
        HMODULE fixa;
        GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_PIN | GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, reinterpret_cast<LPCWSTR>(m), &fixa);
        abrir_placa();
    }
    return TRUE;
}
