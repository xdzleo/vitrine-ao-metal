// Um jogo de mentira que lê o controle de todos os jeitos que um jogo lê, para provar que nada
// do que se aperta no menu do Tungsten chega nele. Compilado só pelo teste
// (`scripts/controle-no-menu-smoke.py`), nunca pelo produto.
//
//   leitor_controle.exe jogo <saida.txt>       janela sem bordas em tela cheia; escreve contagens
//   leitor_controle.exe escondido <saida.txt>  o mesmo, sem aparecer nem tomar a frente
//   leitor_controle.exe frente <exclusivo 0|1> outra janela que toma a frente (o papel do menu)
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#define DIRECTINPUT_VERSION 0x0800
#include <windows.h>
#include <xinput.h>
#include <dinput.h>
#include <hidsdi.h>
#include <setupapi.h>
#include <algorithm>
#include <atomic>
#include <cstdio>
#include <cstring>
#include <string>
#include <thread>
#include <vector>
#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Foundation.Collections.h>
#include <winrt/Windows.Gaming.Input.h>
#include <GameInput.h>
#include <d3d11_1.h>
#include <d3d9.h>
#include <dxgi1_3.h>
#pragma comment(lib, "d3d11")
#pragma comment(lib, "d3d9")
#pragma comment(lib, "dxgi")
#pragma comment(lib, "user32")
#pragma comment(lib, "gdi32")
#pragma comment(lib, "dinput8")
#pragma comment(lib, "dxguid")
#pragma comment(lib, "hid")
#pragma comment(lib, "setupapi")
#pragma comment(lib, "ole32")
#pragma comment(lib, "windowsapp")

enum { XI14, XI14EX, XI910, XITECLA, GINPUT, GIPROXIMA, WGI, WGICRU, DIFUNDO, DIFRENTE, DIBUFFER, RAWSINK, RAWNORMAL, RAWTECLA, HIDARQ, TECLADO, N };
static const char* nomes[N] = {"xinput1_4", "xinput1_4_ex", "xinput9_1_0", "xinput_keystroke", "gameinput", "gameinput_proxima", "windows_gaming_input", "wgi_cru",
    "dinput_fundo", "dinput_frente", "dinput_buffer", "raw_sink", "raw_normal", "raw_tecla", "hid_direto", "teclado"};
static std::atomic<int> lidas[N], ativas[N];
static HWND janela, fundo_raw;
static std::wstring modo_video; static int demora = 0; // ms carregando antes de pedir a tela cheia, como um jogo de verdade
static std::atomic<int> quadros, exclusivo, perdas, ativacoes;
static void conta(int i, bool ativa) { ++lidas[i]; if (ativa) ++ativas[i]; }
static bool longe(LONG v, LONG centro, LONG folga) { return v < centro - folga || v > centro + folga; }

using StateFn = DWORD(WINAPI*)(DWORD, XINPUT_STATE*);
static void xinput(int i, StateFn f) {
    XINPUT_STATE s{}; DWORD vaga = 0;
    while (f && vaga < 4 && f(vaga, &s) != ERROR_SUCCESS) ++vaga;
    if (!f || vaga == 4) return;
    auto& g = s.Gamepad;
    conta(i, (g.wButtons & ~0x400) || g.bLeftTrigger > 20 || g.bRightTrigger > 20 || longe(g.sThumbLX, 0, 6000) || longe(g.sThumbLY, 0, 6000));
}
static bool ativo_di(const DIJOYSTATE2& s) {
    for (auto b : s.rgbButtons) if (b & 0x80) return true;
    return LOWORD(s.rgdwPOV[0]) != 0xFFFF || longe(s.lX, 32767, 8000) || longe(s.lY, 32767, 8000);
}
struct Raw { std::vector<BYTE> parado; };
static bool mudou(Raw& r, const BYTE* p, size_t n) {
    // O primeiro relatório é o parado; os eixos ganham folga, os botões não.
    if (r.parado.size() != n) { r.parado.assign(p, p + n); return false; }
    int dif = 0;
    for (size_t i = 0; i < n; ++i) if (std::abs(int(p[i]) - int(r.parado[i])) > 0) ++dif;
    return dif > 0;
}
static Raw raw_a, raw_b, raw_h;
static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM w, LPARAM l) {
    if (m == WM_INPUT) {
        BYTE b[1024]; UINT n = sizeof b;
        if (GetRawInputData(reinterpret_cast<HRAWINPUT>(l), RID_INPUT, b, &n, sizeof(RAWINPUTHEADER)) != UINT(-1)) {
            auto* r = reinterpret_cast<RAWINPUT*>(b);
            if (r->header.dwType == RIM_TYPEKEYBOARD && r->data.keyboard.VKey == 0xFF) conta(RAWTECLA, true);
            if (r->header.dwType == RIM_TYPEHID) conta(h == fundo_raw ? RAWSINK : RAWNORMAL, mudou(h == fundo_raw ? raw_a : raw_b, r->data.hid.bRawData, r->data.hid.dwSizeHid));
        }
        return DefWindowProcW(h, m, w, l);
    }
    if (m == WM_KEYDOWN && h == janela) conta(TECLADO, true);
    if (m == WM_ACTIVATEAPP && h == janela && !w) ++ativacoes;
    if (m == WM_PAINT && h == janela && !modo_video.empty()) { ValidateRect(h, nullptr); return 0; }
    if (m == WM_PAINT && h == janela) {
        PAINTSTRUCT p; auto dc = BeginPaint(h, &p); RECT r; GetClientRect(h, &r);
        static int passo = 0; ++passo;
        auto verde = CreateSolidBrush(RGB(40, 200, 60)), rosa = CreateSolidBrush(RGB(255, 0, 255));
        RECT f{(passo * 12) % (r.right + 1), 0, 0, r.bottom}; f.right = f.left + r.right / 10;
        RECT a{0, 0, f.left, r.bottom}, c{f.right, 0, r.right, r.bottom};
        FillRect(dc, &a, verde); FillRect(dc, &f, rosa); FillRect(dc, &c, verde);
        DeleteObject(verde); DeleteObject(rosa); EndPaint(h, &p); return 0;
    }
    if (m == WM_TIMER && w == 1) { InvalidateRect(h, nullptr, FALSE); return 0; }
    if (m == WM_TIMER && w == 2) { DestroyWindow(h); return 0; }
    if (m == WM_CLOSE) { DestroyWindow(h); return 0; }
    if (m == WM_DESTROY && h == janela) { PostQuitMessage(0); return 0; }
    return DefWindowProcW(h, m, w, l);
}
static void hid_direto() {
    GUID g; HidD_GetHidGuid(&g);
    auto lista = SetupDiGetClassDevsW(&g, nullptr, nullptr, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
    SP_DEVICE_INTERFACE_DATA d{sizeof d};
    for (DWORD i = 0; SetupDiEnumDeviceInterfaces(lista, nullptr, &g, i, &d); ++i) {
        BYTE b[2048]; auto* det = reinterpret_cast<SP_DEVICE_INTERFACE_DETAIL_DATA_W*>(b); det->cbSize = sizeof *det;
        if (!SetupDiGetDeviceInterfaceDetailW(lista, &d, det, sizeof b, nullptr, nullptr)) continue;
        auto h = CreateFileW(det->DevicePath, GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, nullptr, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, nullptr);
        if (h == INVALID_HANDLE_VALUE) continue;
        PHIDP_PREPARSED_DATA pre{}; HIDP_CAPS caps{};
        if (HidD_GetPreparsedData(h, &pre)) { HidP_GetCaps(pre, &caps); HidD_FreePreparsedData(pre); }
        if (caps.UsagePage == 1 && caps.Usage == 5) {
            std::thread([h, n = caps.InputReportByteLength] {
                std::vector<BYTE> r(n); OVERLAPPED o{}; o.hEvent = CreateEventW(nullptr, TRUE, FALSE, nullptr);
                for (;;) {
                    DWORD lido = 0; ResetEvent(o.hEvent);
                    if (!ReadFile(h, r.data(), n, nullptr, &o) && GetLastError() != ERROR_IO_PENDING) return;
                    if (!GetOverlappedResult(h, &o, &lido, TRUE)) return;
                    if (lido) conta(HIDARQ, mudou(raw_h, r.data(), lido));
                }
            }).detach();
            break;
        }
        CloseHandle(h);
    }
    SetupDiDestroyDeviceInfoList(lista);
}
// O controle virtual do Windows é da Microsoft; os da pessoa, ligados no PC, ficam fora do teste.
static BOOL CALLBACK acha(const DIDEVICEINSTANCEW* d, void* p) {
    if (LOWORD(d->guidProduct.Data1) != 0x045E) return DIENUM_CONTINUE;
    *static_cast<GUID*>(p) = d->guidInstance; return DIENUM_STOP;
}
// Sem entrada recente o Windows recusa a troca: uma tecla que não existe conta como uma.
static void vir_a_frente(HWND h) { keybd_event(0xFF, 0, 0, 0); keybd_event(0xFF, 0, KEYEVENTF_KEYUP, 0); SetForegroundWindow(h); }
static void ler() {
    winrt::init_apartment();
    auto xi14 = LoadLibraryW(L"xinput1_4.dll"), xi9 = LoadLibraryW(L"xinput9_1_0.dll");
    auto f14 = reinterpret_cast<StateFn>(GetProcAddress(xi14, "XInputGetState")), fex = reinterpret_cast<StateFn>(GetProcAddress(xi14, MAKEINTRESOURCEA(100)));
    auto f9 = reinterpret_cast<StateFn>(GetProcAddress(xi9, "XInputGetState"));
    auto tecla = reinterpret_cast<DWORD(WINAPI*)(DWORD, DWORD, XINPUT_KEYSTROKE*)>(GetProcAddress(xi14, "XInputGetKeystroke"));
    IGameInput* gi = nullptr;
    if (auto m = LoadLibraryW(L"GameInput.dll")) if (auto f = reinterpret_cast<HRESULT(WINAPI*)(IGameInput**)>(GetProcAddress(m, "GameInputCreate"))) f(&gi);
    IDirectInput8W* di = nullptr; IDirectInputDevice8W *df = nullptr, *dfr = nullptr, *db = nullptr; GUID id{};
    DirectInput8Create(GetModuleHandleW(nullptr), 0x800, IID_IDirectInput8W, reinterpret_cast<void**>(&di), nullptr);
    if (di) di->EnumDevices(DI8DEVCLASS_GAMECTRL, acha, &id, DIEDFL_ATTACHEDONLY);
    auto abrir = [&](IDirectInputDevice8W** d, DWORD nivel, bool buffer) {
        if (!di || id == GUID{} || FAILED(di->CreateDevice(id, d, nullptr))) return;
        (*d)->SetDataFormat(&c_dfDIJoystick2); (*d)->SetCooperativeLevel(janela, nivel | DISCL_NONEXCLUSIVE);
        if (buffer) { DIPROPDWORD p{{sizeof p, sizeof(DIPROPHEADER), 0, DIPH_DEVICE}, 64}; (*d)->SetProperty(DIPROP_BUFFERSIZE, &p.diph); }
        (*d)->Acquire();
    };
    abrir(&df, DISCL_BACKGROUND, false); abrir(&dfr, DISCL_FOREGROUND, false); abrir(&db, DISCL_BACKGROUND, true);
    hid_direto();
    auto pausa = CreateEventW(nullptr, TRUE, FALSE, L"Local\\Vitrine.Teste.Pausa");
    IGameInputReading* ultima = nullptr;
    for (;;) {
        // Muitos jogos param de ler com outra janela na frente e só voltam a ler depois.
        while (WaitForSingleObject(pausa, 0) == WAIT_OBJECT_0) Sleep(5);
        xinput(XI14, f14); xinput(XI14EX, fex); xinput(XI910, f9);
        if (tecla) { XINPUT_KEYSTROKE k{}; while (tecla(XUSER_INDEX_ANY, 0, &k) == ERROR_SUCCESS) if (k.Flags & XINPUT_KEYSTROKE_KEYDOWN) conta(XITECLA, true); }
        if (gi) { IGameInputReading* r = nullptr; if (SUCCEEDED(gi->GetCurrentReading(GameInputKindGamepad, nullptr, &r)) && r) {
            GameInputGamepadState s{}; if (r->GetGamepadState(&s)) conta(GINPUT, s.buttons || s.leftTrigger > .1f || std::abs(s.leftThumbstickX) > .2f); r->Release(); } }
        if (gi && !ultima) gi->GetCurrentReading(GameInputKindGamepad, nullptr, &ultima);
        while (gi && ultima) { IGameInputReading* r = nullptr; auto hr = gi->GetNextReading(ultima, GameInputKindGamepad, nullptr, &r); ++lidas[GIPROXIMA];
            if (hr == HRESULT(0x838A0003)) break; ultima->Release(); ultima = r; if (FAILED(hr) || !r) { ultima = nullptr; break; }
            GameInputGamepadState s{}; if (r->GetGamepadState(&s)) conta(GIPROXIMA, s.buttons != 0); }
        try { for (auto const& p : winrt::Windows::Gaming::Input::RawGameController::RawGameControllers()) {
            if (p.HardwareVendorId() != 0x045E) continue;
            bool b[64]{}; winrt::Windows::Gaming::Input::GameControllerSwitchPosition w[8]{}; double e[16]{};
            p.GetCurrentReading(winrt::array_view<bool>(b, b + std::min(64, p.ButtonCount())), winrt::array_view<winrt::Windows::Gaming::Input::GameControllerSwitchPosition>(w, w + std::min(8, p.SwitchCount())),
                winrt::array_view<double>(e, e + std::min(16, p.AxisCount())));
            bool a = w[0] != winrt::Windows::Gaming::Input::GameControllerSwitchPosition::Center; for (bool x : b) a |= x;
            // Vara fora do meio ou gatilho puxado: os eixos parados são 0, 0,5 ou 1.
            for (double x : e) a |= (x > .1 && x < .4) || (x > .6 && x < .97);
            conta(WGICRU, a); } } catch (...) {}
        try { for (auto const& p : winrt::Windows::Gaming::Input::Gamepad::Gamepads()) { auto r = p.GetCurrentReading();
            conta(WGI, uint32_t(r.Buttons) || r.LeftTrigger > .1 || std::abs(r.LeftThumbstickX) > .2); } } catch (...) {}
        int i = DIFUNDO;
        for (auto* d : {df, dfr}) { if (d) { DIJOYSTATE2 s{}; auto hr = d->Poll(); hr = d->GetDeviceState(sizeof s, &s);
            if (hr == DIERR_INPUTLOST || hr == DIERR_NOTACQUIRED) d->Acquire(); else if (SUCCEEDED(hr)) conta(i, ativo_di(s)); } ++i; }
        if (db) { DIDEVICEOBJECTDATA o[32]; DWORD n = 32; db->Poll(); auto hr = db->GetDeviceData(sizeof o[0], o, &n, 0);
            if (hr == DIERR_INPUTLOST || hr == DIERR_NOTACQUIRED) db->Acquire(); else if (SUCCEEDED(hr)) { ++lidas[DIBUFFER]; ativas[DIBUFFER] += int(n); } }
        Sleep(8);
    }
}
// TELA CHEIA EXCLUSIVA DE VERDADE, na resolução da mesa (nenhum modo de vídeo muda). O jogo faz
// o que os jogos fazem: perdendo a tela cheia, tenta voltar a ela quando acha que está na frente.
static UINT largura, altura;
static void anda(LONG& x) { static int passo = 0; x = LONG((++passo * 12) % (largura + 1)); }
static void video11(bool flip) {
    Sleep(demora);
    DXGI_SWAP_CHAIN_DESC d{}; d.BufferCount = 2; d.BufferDesc = {largura, altura, {0, 0}, DXGI_FORMAT_R8G8B8A8_UNORM};
    d.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT; d.OutputWindow = janela; d.SampleDesc.Count = 1; d.Windowed = TRUE;
    d.SwapEffect = flip ? DXGI_SWAP_EFFECT_FLIP_DISCARD : DXGI_SWAP_EFFECT_DISCARD; d.Flags = DXGI_SWAP_CHAIN_FLAG_ALLOW_MODE_SWITCH;
    IDXGISwapChain* s = nullptr; ID3D11Device* dev = nullptr; ID3D11DeviceContext* ctx = nullptr;
    if (FAILED(D3D11CreateDeviceAndSwapChain(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr, 0, nullptr, 0, D3D11_SDK_VERSION, &d, &s, &dev, nullptr, &ctx))) return;
    ID3D11DeviceContext1* c1 = nullptr; ctx->QueryInterface(&c1);
    auto entrar = [&] { bool ok = SUCCEEDED(s->SetFullscreenState(TRUE, nullptr)); ctx->ClearState(); s->ResizeBuffers(0, 0, 0, DXGI_FORMAT_UNKNOWN, d.Flags); return ok; };
    entrar(); ULONGLONG tentar = 0;
    for (;;) {
        BOOL cheia = FALSE; s->GetFullscreenState(&cheia, nullptr);
        if (exclusivo.exchange(cheia) && !cheia) { ++perdas; ctx->ClearState(); s->ResizeBuffers(0, 0, 0, DXGI_FORMAT_UNKNOWN, d.Flags); }
        if (!cheia && GetForegroundWindow() == janela && GetTickCount64() > tentar) { tentar = GetTickCount64() + 500; if (IsIconic(janela)) ShowWindow(janela, SW_RESTORE); entrar(); continue; }
        ID3D11Texture2D* t = nullptr; ID3D11RenderTargetView* v = nullptr;
        if (FAILED(s->GetBuffer(0, IID_PPV_ARGS(&t))) || FAILED(dev->CreateRenderTargetView(t, nullptr, &v))) { if (t) t->Release(); Sleep(10); continue; }
        float verde[4] = {.16f, .78f, .24f, 1}, rosa[4] = {1, 0, 1, 1}; D3D11_RECT f{0, 0, 0, LONG(altura)}; anda(f.left); f.right = f.left + largura / 10;
        ctx->ClearRenderTargetView(v, verde); if (c1) c1->ClearView(v, rosa, &f, 1);
        v->Release(); t->Release();
        auto r = s->Present(1, 0); if (r == S_OK) ++quadros; else Sleep(15);
    }
}
static void video9() {
    for (auto ate = GetTickCount64() + demora; GetTickCount64() < ate; Sleep(5)) for (MSG m; PeekMessageW(&m, nullptr, 0, 0, PM_REMOVE);) { TranslateMessage(&m); DispatchMessageW(&m); }
    auto d9 = Direct3DCreate9(D3D_SDK_VERSION); IDirect3DDevice9* dev = nullptr; D3DDISPLAYMODE dm{}; d9->GetAdapterDisplayMode(0, &dm);
    D3DPRESENT_PARAMETERS p{}; p.BackBufferWidth = largura; p.BackBufferHeight = altura; p.BackBufferFormat = D3DFMT_X8R8G8B8; p.BackBufferCount = 1;
    p.SwapEffect = D3DSWAPEFFECT_DISCARD; p.hDeviceWindow = janela; p.Windowed = FALSE; p.FullScreen_RefreshRateInHz = dm.RefreshRate; p.PresentationInterval = D3DPRESENT_INTERVAL_ONE;
    auto hr = d9->CreateDevice(0, D3DDEVTYPE_HAL, janela, D3DCREATE_HARDWARE_VERTEXPROCESSING | D3DCREATE_MULTITHREADED, &p, &dev);
    if (FAILED(hr)) { perdas = -int(hr & 0xffff); return; }
    exclusivo = 1;
    for (;;) {
        // Como todo jogo de Direct3D 9: o vídeo e as mensagens na mesma thread.
        for (MSG m; PeekMessageW(&m, nullptr, 0, 0, PM_REMOVE);) { if (m.message == WM_QUIT) return; TranslateMessage(&m); DispatchMessageW(&m); }
        auto r = dev->TestCooperativeLevel();
        if (r != D3D_OK) { if (exclusivo.exchange(0)) ++perdas; if (r == D3DERR_DEVICENOTRESET && SUCCEEDED(dev->Reset(&p))) { exclusivo = 1; continue; } Sleep(20); continue; }
        D3DRECT f{0, 0, 0, LONG(altura)}; anda(f.x1); f.x2 = std::min<LONG>(f.x1 + largura / 10, largura);
        dev->Clear(0, nullptr, D3DCLEAR_TARGET, D3DCOLOR_XRGB(40, 200, 60), 1, 0); if (f.x2 > f.x1) dev->Clear(1, &f, D3DCLEAR_TARGET, D3DCOLOR_XRGB(255, 0, 255), 1, 0);
        if (SUCCEEDED(dev->Present(nullptr, nullptr, nullptr, nullptr))) ++quadros; else Sleep(15);
    }
}
static HWND criar(const wchar_t* titulo, bool visivel) {
    WNDCLASSW c{}; c.lpfnWndProc = proc; c.hInstance = GetModuleHandleW(nullptr); c.lpszClassName = L"Leitor"; RegisterClassW(&c);
    return CreateWindowExW(0, L"Leitor", titulo, WS_POPUP | (visivel ? WS_VISIBLE : 0), 0, 0, visivel ? GetSystemMetrics(SM_CXSCREEN) : 0, visivel ? GetSystemMetrics(SM_CYSCREEN) : 0, nullptr, nullptr, c.hInstance, nullptr);
}
int wmain(int argc, wchar_t** argv) {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    // Sem argumentos (aberto pelo Tungsten): o jogo, escrevendo ao lado do executável.
    wchar_t aqui[MAX_PATH]{}; GetModuleFileNameW(nullptr, aqui, MAX_PATH); wcscpy_s(wcsrchr(aqui, L'\\') + 1, 16, L"s.json");
    wchar_t modo[] = L"jogo"; wchar_t* sem[] = {argv[0], modo, aqui};
    if (argc < 3) argv = sem;
    bool escondido = !wcscmp(argv[1], L"escondido"), jogo = escondido || !wcscmp(argv[1], L"jogo");
    std::wstring saida = argv[2];
    // `atraso.txt` ao lado: quantos ms até a primeira janela, como um jogo que demora a abrir.
    if (jogo) { auto p = std::wstring(aqui); int ms = 0; if (auto v = _wfopen((p.substr(0, p.rfind(L'\\')) + L"\\atraso.txt").c_str(), L"rt")) { (void)fwscanf_s(v, L"%d", &ms); fclose(v); } Sleep(ms); }
    janela = criar(jogo ? L"Jogo falso" : L"Menu falso", !escondido);
    SetTimer(janela, 1, 16, nullptr); SetTimer(janela, 2, 150000, nullptr);
    if (!escondido) vir_a_frente(janela);
    if (jogo) {
        // `video.txt` ao lado: dx11 (cópia), dx11flip ou dx9, em tela cheia exclusiva.
        auto pasta = std::wstring(aqui); pasta = pasta.substr(0, pasta.rfind(L'\\'));
        if (auto v = _wfopen((pasta + L"\\video.txt").c_str(), L"rt")) { wchar_t b[32]{}; if (fwscanf_s(v, L"%31ls %d", b, 32, &demora) >= 1) modo_video = b; fclose(v); }
        largura = UINT(GetSystemMetrics(SM_CXSCREEN)); altura = UINT(GetSystemMetrics(SM_CYSCREEN));
        // O Direct3D 9 cria a tela cheia na thread da janela; ela é a única que recebe as mensagens.
        if (!modo_video.empty() && modo_video != L"dx9") std::thread(video11, modo_video == L"dx11flip").detach();
        fundo_raw = criar(L"", false);
        // O mesmo aparelho só tem um registro por processo: o de fundo é o pior caso.
        RAWINPUTDEVICE r[2]{{1, 5, RIDEV_INPUTSINK, fundo_raw}, {1, 6, RIDEV_INPUTSINK, fundo_raw}}; RegisterRawInputDevices(r, 2, sizeof r[0]);
        std::thread(ler).detach();
        std::thread([saida] { for (;;) {
            auto t = saida + L".tmp"; if (auto f = _wfopen(t.c_str(), L"wb")) { fprintf(f, "{\"video\":{\"quadros\":%d,\"exclusivo\":%d,\"perdas\":%d,\"avisos_de_perda\":%d,\"minimizado\":%d,\"topo\":%d},\"janela\":%llu,\"frente\":%d", quadros.load(), exclusivo.load(), perdas.load(), ativacoes.load(), IsIconic(janela) ? 1 : 0, GetWindowLongW(janela, GWL_EXSTYLE) & WS_EX_TOPMOST ? 1 : 0, static_cast<unsigned long long>(reinterpret_cast<uintptr_t>(janela)), GetForegroundWindow() == janela ? 1 : 0);
                for (int i = 0; i < N; ++i) fprintf(f, ",\"%s\":[%d,%d]", nomes[i], lidas[i].load(), ativas[i].load()); fprintf(f, "}"); fclose(f);
                MoveFileExW(t.c_str(), saida.c_str(), MOVEFILE_REPLACE_EXISTING); } Sleep(100); } }).detach();
        if (modo_video == L"dx9") { video9(); return 0; }
    } else {
        if (saida == L"1") {
            // O GameInput novo (o do redistribuível), como o Tungsten usa.
            if (auto m = LoadLibraryW(L"GameInput.dll")) if (auto f = reinterpret_cast<HRESULT(WINAPI*)(IGameInput**)>(GetProcAddress(m, "GameInputCreate"))) {
                IGameInput* gi = nullptr; if (SUCCEEDED(f(&gi)) && gi) gi->SetFocusPolicy(static_cast<GameInputFocusPolicy>(2)); } }
    }
    MSG m; while (GetMessageW(&m, nullptr, 0, 0) > 0) { TranslateMessage(&m); DispatchMessageW(&m); }
    return 0;
}
