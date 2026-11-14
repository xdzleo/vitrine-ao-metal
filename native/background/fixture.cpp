// Hidden Win32 fixture. Never activates a window or sends real keyboard/mouse input.
#include "protocol.h"
#include "MinHook.h"
#include <filesystem>
#include <cstdio>
static HWND window;
static int lost_focus = 0, key_messages = 0, inactive_messages = 0;
static void (WINAPI* enable_xinput)(BOOL) = nullptr;
static int (WINAPI* xinput_enabled)() = nullptr;
static std::filesystem::path output;
static bool simulated_monitor = false;
static SRWLOCK cursor_lock = SRWLOCK_INIT;
static RECT cursor_clip{-10000, -10000, 10000, 10000};
static volatile LONG clip_clears = 0;
static BOOL WINAPI fixture_clip(const RECT* rect) {
    AcquireSRWLockExclusive(&cursor_lock);
    cursor_clip = rect ? *rect : RECT{-10000, -10000, 10000, 10000};
    if (!rect) InterlockedIncrement(&clip_clears);
    ReleaseSRWLockExclusive(&cursor_lock);
    return TRUE;
}
static BOOL WINAPI fixture_get_clip(RECT* rect) {
    AcquireSRWLockShared(&cursor_lock); *rect = cursor_clip; ReleaseSRWLockShared(&cursor_lock);
    return TRUE;
}
static decltype(&MonitorFromWindow) original_monitor = nullptr;
static HMONITOR WINAPI fixture_monitor(HWND hwnd, DWORD flags) {
    // Test-only process-local API double. No display or driver is created.
    return hwnd == window ? reinterpret_cast<HMONITOR>(uintptr_t(0x7ff12345)) : original_monitor(hwnd, flags);
}

// A DirectInput keyboard opened in the background, read on every tick: proves that the
// compatibility DLL's hooks on the device's methods are in place and keep the calls working.
static void* di_device = nullptr;
static BYTE di_first = 0;
static int di_reads = 0;
using DiPlainFn = HRESULT (STDMETHODCALLTYPE*)(void*);
static void** di_table(void* object) { return *static_cast<void***>(object); }
static void open_dinput() {
    struct ObjFormat { const GUID* guid; DWORD offset, type, flags; };
    struct DataFormat { DWORD size, object_size, flags, data_size, count; ObjFormat* objects; };
    static const GUID iid = {0xBF798031, 0x483A, 0x4DA2, {0xAA, 0x99, 0x5D, 0x64, 0xED, 0x36, 0x97, 0x00}};
    static const GUID keyboard = {0x6F1D2B61, 0xD5A0, 0x11CF, {0xBF, 0xC7, 0x44, 0x45, 0x53, 0x54, 0x00, 0x00}};
    static const GUID key = {0x55728220, 0xD33C, 0x11CF, {0xBF, 0xC7, 0x44, 0x45, 0x53, 0x54, 0x00, 0x00}};
    static ObjFormat objects[256];
    for (DWORD i = 0; i < 256; ++i) objects[i] = {&key, i, 0x8000000C | (i << 8), 0};
    static DataFormat format{sizeof(DataFormat), sizeof(ObjFormat), 2, 256, 256, objects};
    using CreateFn = HRESULT (WINAPI*)(HINSTANCE, DWORD, const GUID&, void**, void*);
    using DeviceFn = HRESULT (STDMETHODCALLTYPE*)(void*, const GUID&, void**, void*);
    using FormatFn = HRESULT (STDMETHODCALLTYPE*)(void*, const DataFormat*);
    using LevelFn = HRESULT (STDMETHODCALLTYPE*)(void*, HWND, DWORD);
    auto module = LoadLibraryW(L"dinput8.dll");
    auto create = module ? reinterpret_cast<CreateFn>(GetProcAddress(module, "DirectInput8Create")) : nullptr;
    void* input = nullptr; void* device = nullptr;
    if (!create || FAILED(create(GetModuleHandleW(nullptr), 0x0800, iid, &input, nullptr)) || !input) return;
    if (FAILED(reinterpret_cast<DeviceFn>(di_table(input)[3])(input, keyboard, &device, nullptr)) || !device) return;
    auto table = di_table(device);
    di_first = *static_cast<BYTE*>(table[9]);
    if (SUCCEEDED(reinterpret_cast<FormatFn>(table[11])(device, &format))
        && SUCCEEDED(reinterpret_cast<LevelFn>(table[13])(device, window, 8 | 2))
        && SUCCEEDED(reinterpret_cast<DiPlainFn>(table[7])(device))) di_device = device;
}
static void write_state() {
    if (enable_xinput) enable_xinput(FALSE);
    bool di_patched = false;
    if (di_device) {
        using StateFn = HRESULT (STDMETHODCALLTYPE*)(void*, DWORD, void*);
        BYTE keys[256]{};
        auto table = di_table(di_device);
        reinterpret_cast<DiPlainFn>(table[25])(di_device);
        if (SUCCEEDED(reinterpret_cast<StateFn>(table[9])(di_device, sizeof(keys), keys))) ++di_reads;
        di_patched = *static_cast<BYTE*>(table[9]) != di_first;
    }
    auto temp = output; temp += L".tmp";
    auto file = _wfopen(temp.c_str(), L"wb"); if (!file) return;
    RECT clip{}; fixture_get_clip(&clip);
    fprintf(file, "{\"pid\":%lu,\"born\":%llu,\"window\":%llu,\"foreground\":%llu,\"focus\":%llu,\"active\":%llu,\"lost_focus\":%d,\"inactive\":%d,\"keys\":%d,\"xinput\":%d,\"simulated_monitor\":%s,\"clip_left\":%ld,\"clip_clears\":%ld,\"dinput\":%d,\"dinput_patched\":%s}\n",
        GetCurrentProcessId(), static_cast<unsigned long long>(creation_time(GetCurrentProcess())),
        static_cast<unsigned long long>(reinterpret_cast<uintptr_t>(window)),
        static_cast<unsigned long long>(reinterpret_cast<uintptr_t>(GetForegroundWindow())),
        static_cast<unsigned long long>(reinterpret_cast<uintptr_t>(GetFocus())),
        static_cast<unsigned long long>(reinterpret_cast<uintptr_t>(GetActiveWindow())),
        lost_focus, inactive_messages, key_messages, xinput_enabled ? xinput_enabled() : -1, simulated_monitor ? "true" : "false", clip.left, InterlockedCompareExchange(&clip_clears, 0, 0), di_reads, di_patched ? "true" : "false");
    fclose(file); MoveFileExW(temp.c_str(), output.c_str(), MOVEFILE_REPLACE_EXISTING);
}
static LRESULT CALLBACK wndproc(HWND hwnd, UINT message, WPARAM w, LPARAM l) {
    if (message == WM_TIMER) { write_state(); return 0; }
    if (message == WM_KILLFOCUS) ++lost_focus;
    if (message == WM_ACTIVATE && LOWORD(w) == WA_INACTIVE) ++inactive_messages;
    if (message == WM_KEYDOWN) ++key_messages;
    if (message == WM_APP + 101) {
        wchar_t path[32768]{}; GetModuleFileNameW(nullptr, path, _countof(path));
        auto dll = std::filesystem::path(path).parent_path() / L"xinput1_3.dll";
        auto module = LoadLibraryW(dll.c_str());
        if (module) {
            enable_xinput = reinterpret_cast<decltype(enable_xinput)>(GetProcAddress(module, "XInputEnable"));
            xinput_enabled = reinterpret_cast<decltype(xinput_enabled)>(GetProcAddress(module, "FixtureEnabled"));
        }
        return 0;
    }
    if (message == WM_APP + 103) {
        wchar_t path[32768]{}; GetModuleFileNameW(nullptr, path, _countof(path));
        auto dll = std::filesystem::path(path).parent_path() / L"EasyAntiCheat.dll";
        LoadLibraryW(dll.c_str()); // Test double copied by the test runner, never a real anti-cheat.
        return 0;
    }
    if (message == WM_APP + 106) { open_dinput(); return 0; }
    if (message == WM_APP + 104) { RECT rect{11, 22, 333, 444}; ClipCursor(&rect); return 0; }
    if (message == WM_APP + 105) { RECT rect{500, 600, 900, 1000}; fixture_clip(&rect); return 0; }
    if (message == WM_CLOSE) { DestroyWindow(hwnd); return 0; }
    if (message == WM_DESTROY) { PostQuitMessage(0); return 0; }
    return DefWindowProcW(hwnd, message, w, l);
}
struct Placement { HMONITOR foreground; RECT rect{}; bool found = false; };
static BOOL CALLBACK monitor(HMONITOR m, HDC, LPRECT rect, LPARAM data) {
    auto p = reinterpret_cast<Placement*>(data);
    if (m != p->foreground) { p->rect = *rect; p->found = true; return FALSE; }
    return TRUE;
}
int wmain(int argc, wchar_t** argv) {
    if (argc < 2 || argc > 3) return 2;
    output = argv[1];
    Placement placement{MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTONEAREST)};
    EnumDisplayMonitors(nullptr, nullptr, monitor, reinterpret_cast<LPARAM>(&placement));
    if (!placement.found) {
        if (argc != 3 || wcscmp(argv[2], L"--simulate-second-monitor") != 0) return 77;
        simulated_monitor = true;
    }
    WNDCLASSW cls{}; cls.lpfnWndProc = wndproc; cls.hInstance = GetModuleHandleW(nullptr);
    cls.lpszClassName = L"Vitrine.Background.HiddenFixture";
    if (!RegisterClassW(&cls)) return 3;
    window = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, cls.lpszClassName, L"Vitrine background fixture",
        WS_OVERLAPPED, placement.rect.left + 100, placement.rect.top + 100, 320, 200, nullptr, nullptr, cls.hInstance, nullptr);
    if (!window) return 4;
    // Cursor APIs are always process-local test doubles: these checks never
    // confine, release or reposition the user's actual desktop cursor.
    auto user32 = GetModuleHandleW(L"user32.dll");
    if (MH_Initialize() != MH_OK
        || MH_CreateHook(reinterpret_cast<void*>(GetProcAddress(user32, "ClipCursor")), reinterpret_cast<void*>(fixture_clip), nullptr) != MH_OK
        || MH_CreateHook(reinterpret_cast<void*>(GetProcAddress(user32, "GetClipCursor")), reinterpret_cast<void*>(fixture_get_clip), nullptr) != MH_OK
        || MH_EnableHook(MH_ALL_HOOKS) != MH_OK) return 6;
    if (simulated_monitor) {
        auto address = reinterpret_cast<void*>(GetProcAddress(GetModuleHandleW(L"user32.dll"), "MonitorFromWindow"));
        if (MH_CreateHook(address, reinterpret_cast<void*>(fixture_monitor),
            reinterpret_cast<void**>(&original_monitor)) != MH_OK || MH_EnableHook(address) != MH_OK) return 5;
    }
    SetTimer(window, 1, 50, nullptr);
    write_state();
    MSG msg{};
    while (GetMessageW(&msg, nullptr, 0, 0) > 0) { TranslateMessage(&msg); DispatchMessageW(&msg); }
    return 0;
}
