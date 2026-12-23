// EXCLUSIVE FULLSCREEN THAT CANNOT BE LOST. DXGI drops it as soon as any opaque window covers
// the game (measured, D3D11, copy and flip models), whatever the game believes about its focus.
// A game that still thinks it is in front asks for it again, gets it, loses it again: the
// screen flashes for as long as the menu is open. From the first menu on, the request is
// answered here: the window covers the monitor without borders and DXGI is never asked, so
// the menu, this one and all the next, goes over the game with nothing to lose.
//
// THE MONITOR ONLY BLINKS WHEN THE REAL MODE IS ENTERED OR LEFT (its signal stops: measured, and
// with HDR it takes the monitor a second or more to come back). So the way to never blink is to
// be here before the first request. A game that was faster is taken out at once, while the
// monitor is still coming back from the game's own switch.
#pragma once
#include <dxgi1_2.h>
#include <d3d11.h>

static bool virtual_wanted();
using SwapSetFn = HRESULT (STDMETHODCALLTYPE*)(IDXGISwapChain*, BOOL, IDXGIOutput*);
using SwapGetFn = HRESULT (STDMETHODCALLTYPE*)(IDXGISwapChain*, BOOL*, IDXGIOutput**);
using SwapDescFn = HRESULT (STDMETHODCALLTYPE*)(IDXGISwapChain*, DXGI_SWAP_CHAIN_DESC*);
using SwapTargetFn = HRESULT (STDMETHODCALLTYPE*)(IDXGISwapChain*, const DXGI_MODE_DESC*);
using SwapFullDescFn = HRESULT (STDMETHODCALLTYPE*)(IDXGISwapChain1*, DXGI_SWAP_CHAIN_FULLSCREEN_DESC*);
static SwapSetFn swap_set; static SwapGetFn swap_get; static SwapDescFn swap_desc;
static SwapTargetFn swap_target; static SwapFullDescFn swap_full_desc;
using SwapPresentFn = HRESULT (STDMETHODCALLTYPE*)(IDXGISwapChain*, UINT, UINT);
using SwapPresent1Fn = HRESULT (STDMETHODCALLTYPE*)(IDXGISwapChain1*, UINT, UINT, const DXGI_PRESENT_PARAMETERS*);
static SwapPresentFn swap_present; static SwapPresent1Fn swap_present1;
// The game is in the real exclusive mode right now: the dashboard waits before covering it.
static std::atomic<bool> really_exclusive{false};
// It asked for fullscreen, whoever answered.
static std::atomic<bool> asked_fullscreen{false};
static ULONGLONG arrived = 0;
static bool just_arrived() { return (asked() & 8) && GetTickCount64() - arrived < 2500; }
// Kept in the swap chain itself, so it dies with it.
struct Virtual { BOOL on; LONG style, ex; RECT rect; };
static const GUID VIRTUAL_ID = {0x5a7e6f0c, 0x91d3, 0x4b52, {0x9c, 0x1e, 0x56, 0x49, 0x54, 0x52, 0x49, 0x4e}};
static Virtual virtual_of(IDXGISwapChain* swap) {
    Virtual v{}; UINT size = sizeof(v);
    if (FAILED(swap->GetPrivateData(VIRTUAL_ID, &size, &v)) || size != sizeof(v)) v = {};
    return v;
}
static HWND swap_window(IDXGISwapChain* swap) {
    DXGI_SWAP_CHAIN_DESC desc{};
    return SUCCEEDED(swap_desc(swap, &desc)) ? desc.OutputWindow : nullptr;
}
static bool cover(HWND window, IDXGIOutput* target, bool above) {
    DXGI_OUTPUT_DESC output{}; MONITORINFO info{sizeof(info)}; RECT to{};
    if (target && SUCCEEDED(target->GetDesc(&output)) && output.AttachedToDesktop) to = output.DesktopCoordinates;
    else if (GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &info)) to = info.rcMonitor;
    else return false;
    auto style = (GetWindowLongW(window, GWL_STYLE) & ~(WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_MINIMIZE | WS_MAXIMIZE)) | WS_POPUP | WS_VISIBLE;
    auto ex = GetWindowLongW(window, GWL_EXSTYLE) & ~(WS_EX_DLGMODALFRAME | WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_STATICEDGE);
    if (IsIconic(window)) (real_show ? real_show : ShowWindow)(window, SW_SHOWNOACTIVATE);
    SetWindowLongW(window, GWL_STYLE, style); SetWindowLongW(window, GWL_EXSTYLE, ex);
    // Never "always on top": the dashboard's place is above it. Never activated: whoever has
    // the focus keeps it. `above`: over the other normal windows, while the game is still the
    // one in front; DXGI may give it back under them, and the dashboard's old picture showed.
    bool lower = (ex & WS_EX_TOPMOST) != 0;
    if (lower) SetWindowPos(window, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
    return SetWindowPos(window, HWND_TOP, to.left, to.top, to.right - to.left, to.bottom - to.top,
        SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_NOOWNERZORDER | (above ? 0 : SWP_NOZORDER)) != 0;
}
static HRESULT STDMETHODCALLTYPE quiet_swap_set(IDXGISwapChain* swap, BOOL full, IDXGIOutput* target) {
    auto v = virtual_of(swap); auto window = swap_window(swap);
    if (full) asked_fullscreen.store(true);
    if (full && virtual_wanted() && window) {
        BOOL real = FALSE; swap_get(swap, &real, nullptr);
        if (real) return swap_set(swap, full, target); // it still has the real one: DXGI knows best
        if (!v.on) { v.style = GetWindowLongW(window, GWL_STYLE); v.ex = GetWindowLongW(window, GWL_EXSTYLE); GetWindowRect(window, &v.rect); }
        if (cover(window, target, GetAncestor(real_foreground(), GA_ROOT) == window)) { v.on = TRUE; swap->SetPrivateData(VIRTUAL_ID, sizeof(v), &v); return S_OK; }
    }
    if (v.on) {
        Virtual none{}; swap->SetPrivateData(VIRTUAL_ID, sizeof(none), &none);
        if (window) {
            SetWindowLongW(window, GWL_STYLE, (v.style & ~(WS_MINIMIZE | WS_MAXIMIZE)) | WS_VISIBLE); SetWindowLongW(window, GWL_EXSTYLE, v.ex & ~WS_EX_TOPMOST);
            SetWindowPos(window, nullptr, v.rect.left, v.rect.top, v.rect.right - v.rect.left, v.rect.bottom - v.rect.top, SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_NOOWNERZORDER);
        }
        if (!full) return S_OK;
    }
    return swap_set(swap, full, target);
}
// THE FIRST MENU: the way out of the real mode is taken here, in the game's own thread, while it
// still has the focus and before the dashboard comes up. Left to DXGI, it happens under the
// menu and Windows hands the focus to some other window in the middle of it.
static bool leave_exclusive(IDXGISwapChain* swap) {
    static std::atomic<ULONGLONG> again{0};
    asked_fullscreen.store(true);
    if (GetTickCount64() < again.load()) return false;
    again.store(GetTickCount64() + 1000);
    DXGI_SWAP_CHAIN_DESC desc{};
    if (FAILED(swap_desc(swap, &desc)) || !desc.OutputWindow) return false;
    IDXGIOutput* output = nullptr; swap->GetContainingOutput(&output);
    Virtual v{TRUE, GetWindowLongW(desc.OutputWindow, GWL_STYLE), GetWindowLongW(desc.OutputWindow, GWL_EXSTYLE), {}};
    if (SUCCEEDED(swap_set(swap, FALSE, nullptr))) {
        // The window as the game had it before going fullscreen, for the day it leaves it.
        v.style = GetWindowLongW(desc.OutputWindow, GWL_STYLE); v.ex = GetWindowLongW(desc.OutputWindow, GWL_EXSTYLE); GetWindowRect(desc.OutputWindow, &v.rect);
        cover(desc.OutputWindow, output, true);
        // The copy model goes on as it is and the game never knows. The flip model needs new
        // buffers, and while the game holds the old ones only it can make them: it is told the
        // truth, does what it does after any Alt+Tab, and asks for fullscreen again.
        bool flip = desc.SwapEffect == DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL || desc.SwapEffect == DXGI_SWAP_EFFECT_FLIP_DISCARD;
        if (!flip || SUCCEEDED(swap->ResizeBuffers(0, 0, 0, DXGI_FORMAT_UNKNOWN, desc.Flags))) swap->SetPrivateData(VIRTUAL_ID, sizeof(v), &v);
        really_exclusive.store(false);
    }
    if (output) output->Release();
    return true;
}
static void before_present(IDXGISwapChain* swap, UINT flags) {
    if (flags & DXGI_PRESENT_TEST) return;
    static std::atomic<unsigned> count{0};
    bool asked_now = menu_flag();
    if (!asked_now && !just_arrived() && count++ % 16) return;
    BOOL real = FALSE;
    if (FAILED(swap_get(swap, &real, nullptr))) return;
    really_exclusive.store(real != FALSE);
    if (real) asked_fullscreen.store(true);
    // THE MONITOR GOES DARK ON THE WAY OUT (a second or more with HDR), so it is not left for the
    // menu: it happens once, soon after the game's own switch into fullscreen. A game that finds
    // another way back in is left alone after the second time, or the screen would never stop.
    static std::atomic<int> early{0};
    if (!real || !virtual_wanted() || (InterlockedCompareExchange(&state->menu, 0, 0) & 4)) return;
    if (asked_now) leave_exclusive(swap);
    else if (((asked() & 4) || just_arrived()) && early.load() < 2 && leave_exclusive(swap)) ++early;
}
static HRESULT STDMETHODCALLTYPE quiet_present(IDXGISwapChain* swap, UINT interval, UINT flags) {
    before_present(swap, flags); return swap_present(swap, interval, flags);
}
static HRESULT STDMETHODCALLTYPE quiet_present1(IDXGISwapChain1* swap, UINT interval, UINT flags, const DXGI_PRESENT_PARAMETERS* parameters) {
    before_present(swap, flags); return swap_present1(swap, interval, flags, parameters);
}
static HRESULT STDMETHODCALLTYPE quiet_swap_get(IDXGISwapChain* swap, BOOL* full, IDXGIOutput** target) {
    auto result = swap_get(swap, full, target);
    if (FAILED(result) || !virtual_of(swap).on) return result;
    if (full) *full = TRUE;
    if (target && !*target) swap->GetContainingOutput(target);
    return result;
}
static HRESULT STDMETHODCALLTYPE quiet_swap_desc(IDXGISwapChain* swap, DXGI_SWAP_CHAIN_DESC* desc) {
    auto result = swap_desc(swap, desc);
    if (SUCCEEDED(result) && desc && virtual_of(swap).on) desc->Windowed = FALSE;
    return result;
}
static HRESULT STDMETHODCALLTYPE quiet_swap_full_desc(IDXGISwapChain1* swap, DXGI_SWAP_CHAIN_FULLSCREEN_DESC* desc) {
    auto result = swap_full_desc(swap, desc);
    if (SUCCEEDED(result) && desc && virtual_of(swap).on) desc->Windowed = FALSE;
    return result;
}
// In fullscreen this changes the monitor's mode; here the picture is stretched to the window.
static HRESULT STDMETHODCALLTYPE quiet_swap_target(IDXGISwapChain* swap, const DXGI_MODE_DESC* mode) {
    return virtual_of(swap).on ? S_OK : swap_target(swap, mode);
}
// EVERY OVERLAY WANTS `Present`. Some write their jump over its first bytes again whenever a swap
// chain is created, and a jump of ours there is simply gone (seen on this PC). Its place in the
// class's table is nobody's: whatever they do to the code still runs, after ours.
template<typename T> static bool quiet_slot(void** slot, T replacement, T* original) {
    DWORD before = 0;
    if (!pin(slot) || !VirtualProtect(slot, sizeof(void*), PAGE_READWRITE, &before)) return false;
    *original = reinterpret_cast<T>(*slot);
    InterlockedExchangePointer(slot, reinterpret_cast<void*>(replacement));
    DWORD ignored = 0; VirtualProtect(slot, sizeof(void*), before, &ignored);
    return true;
}
// The methods are found through a swap chain of our own, on the software device and with no window
// (one made before the game's would settle the process's DPI awareness for it); it shares its
// table with the ones games make (checked, 32 and 64 bits). Only code of the system's DXGI is
// ever hooked (never another overlay's).
static bool swap_done = false;
static void swap_hooks() {
    if (swap_done || !GetModuleHandleW(L"dxgi.dll")) return;
    swap_done = true;
    wchar_t system[MAX_PATH]{}, path[MAX_PATH]{}; GetSystemDirectoryW(system, MAX_PATH);
    auto module = LoadLibraryW((std::wstring(system) + L"\\d3d11.dll").c_str());
    auto create = module ? reinterpret_cast<PFN_D3D11_CREATE_DEVICE>(GetProcAddress(module, "D3D11CreateDevice")) : nullptr;
    ID3D11Device* device = nullptr; IDXGIDevice* dxgi = nullptr; IDXGIAdapter* adapter = nullptr; IDXGIFactory2* factory = nullptr; IDXGISwapChain1* swap = nullptr;
    if (!create || FAILED(create(nullptr, D3D_DRIVER_TYPE_WARP, nullptr, D3D11_CREATE_DEVICE_BGRA_SUPPORT, nullptr, 0, D3D11_SDK_VERSION, &device, nullptr, nullptr))) return;
    DXGI_SWAP_CHAIN_DESC1 desc{}; desc.Width = desc.Height = 8; desc.Format = DXGI_FORMAT_B8G8R8A8_UNORM; desc.SampleDesc.Count = 1;
    desc.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT; desc.BufferCount = 2; desc.SwapEffect = DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL;
    if (SUCCEEDED(device->QueryInterface(&dxgi)) && SUCCEEDED(dxgi->GetAdapter(&adapter)) && SUCCEEDED(adapter->GetParent(IID_PPV_ARGS(&factory)))
        && SUCCEEDED(factory->CreateSwapChainForComposition(device, &desc, nullptr, &swap)) && swap) {
        auto ours = [&](void* address) {
            HMODULE owner{};
            if (!pin(address) || !GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, reinterpret_cast<LPCWSTR>(address), &owner)
                || !GetModuleFileNameW(owner, path, MAX_PATH)) return false;
            // In a 32-bit process the path comes back as System32 or as SysWOW64.
            wchar_t wow[MAX_PATH]{}; GetSystemWow64DirectoryW(wow, MAX_PATH);
            return _wcsicmp(path, (std::wstring(system) + L"\\dxgi.dll").c_str()) == 0 || (wow[0] && _wcsicmp(path, (std::wstring(wow) + L"\\dxgi.dll").c_str()) == 0);
        };
        auto table = *reinterpret_cast<void***>(swap);
        if (ours(table[10]) && ours(table[11]) && ours(table[12]) && ours(table[14])
            && quiet_hook<SwapDescFn>(table[12], quiet_swap_desc, &swap_desc) && quiet_hook<SwapGetFn>(table[11], quiet_swap_get, &swap_get)
            && quiet_hook<SwapTargetFn>(table[14], quiet_swap_target, &swap_target)) {
            if (ours(table[19])) quiet_hook<SwapFullDescFn>(table[19], quiet_swap_full_desc, &swap_full_desc);
            quiet_hook<SwapSetFn>(table[10], quiet_swap_set, &swap_set);
            // Last: they need the others.
            if (swap_set) {
                quiet_slot<SwapPresentFn>(&table[8], quiet_present, &swap_present);
                quiet_slot<SwapPresent1Fn>(&table[22], quiet_present1, &swap_present1);
            }
        }
        swap->Release();
    }
    if (factory) factory->Release(); if (adapter) adapter->Release(); if (dxgi) dxgi->Release();
    device->Release();
}
