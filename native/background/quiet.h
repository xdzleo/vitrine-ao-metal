// THE GAME BEHIND THE MENU HEARS NOTHING. While the dashboard says `menu`, every way a game
// reads a controller answers "connected and untouched". Losing the focus is not enough: XInput,
// Windows.Gaming.Input and background DirectInput/raw input keep delivering the buttons to a
// window that is not in front (measured), so navigating the menu also played the game.
//
// Nothing here pretends anything about focus or windows: these hooks alone are the light mode.
#pragma once
#include "MinHook.h"
#include <atomic>
#include <roapi.h>
#include <winstring.h>
#include <windows.gaming.input.h>

static bool menu_flag();

// THE BUTTON THAT CLOSES THE MENU IS STILL DOWN when the game comes back: without this, the A
// of "return to game" is also a jump. After the menu, a reader stays quiet until its own
// buttons are released (at most a moment, for whoever is already holding the trigger).
// Many games stop reading while another window is in front, and their first read comes after
// the menu is gone: `last_menu` (kept by the worker) makes that read wait for the release too.
static std::atomic<ULONGLONG> last_menu{0};
static constexpr ULONGLONG AFTER_MENU_MS = 400;
struct Release {
    std::atomic<bool> held{false};
    std::atomic<ULONGLONG> until{0}, done{0};
    bool quiet(bool pressed) {
        if (menu_flag()) { held.store(true); until.store(0); return true; }
        auto last = last_menu.load();
        if (!held.load() && (!last || done.load() >= last)) return false;
        auto now = GetTickCount64();
        if (!held.load()) {
            if (now - last > AFTER_MENU_MS) { done.store(now); return false; }
            held.store(true); until.store(0);
        }
        auto limit = until.load();
        if (!limit) { limit = now + 1500; until.store(limit); }
        if (pressed && now < limit) return true;
        done.store(now); held.store(false);
        return false;
    }
};
// One per controller: the second pad, untouched, must not free the button held on the first.
struct Releases {
    std::atomic<void*> key[8]{}; Release each[8];
    Release& of(void* device) {
        for (int i = 0; i < 7; ++i) {
            void* free = nullptr;
            if (key[i].load() == device || key[i].compare_exchange_strong(free, device) || free == device) return each[i];
        }
        return each[7];
    }
};
// Where an axis rests: a stick in the middle, a trigger at the end. Learned from what the game
// itself reads while playing, so no table of controllers is needed.
struct Rest {
    std::atomic<unsigned> middle{0}, end{0};
    void see(double v) { if (v > .42 && v < .58) ++middle; else if (v < .02) ++end; }
    double value() const { return end.load() > middle.load() ? 0. : .5; }
};
// ONE MATRIX COMPONENT AT A TIME. MinHook suspends every other thread while it writes; the quick
// resume component (native/retomar) hooks the same process, and two of them at once would suspend
// each other forever.
struct HooksTurn {
    HANDLE mutex{};
    HooksTurn() {
        wchar_t name[64]{}; swprintf_s(name, L"Local\\Matrix.Ganchos.%lu", GetCurrentProcessId());
        mutex = CreateMutexW(nullptr, FALSE, name);
        if (mutex) WaitForSingleObject(mutex, 5000);
    }
    ~HooksTurn() { if (mutex) { ReleaseMutex(mutex); CloseHandle(mutex); } }
};
template<typename T> static bool quiet_hook(void* target, T replacement, T* original) {
    if (*original) return true;
    HooksTurn turn;
    if (MH_CreateHook(target, reinterpret_cast<void*>(replacement), reinterpret_cast<void**>(original)) != MH_OK) { *original = nullptr; return false; }
    if (MH_EnableHook(target) == MH_OK) return true;
    MH_RemoveHook(target); *original = nullptr; return false;
}
// The code being hooked must outlive the hook.
static bool pin(void* address) {
    HMODULE module{};
    return GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN, reinterpret_cast<LPCWSTR>(address), &module) != 0;
}

/* ---------------------------------------------------------------- Windows.Gaming.Input */
namespace wgi = ABI::Windows::Gaming::Input;
using WgiPadFn = HRESULT (STDMETHODCALLTYPE*)(void*, wgi::GamepadReading*);
using WgiRawFn = HRESULT (STDMETHODCALLTYPE*)(void*, UINT32, boolean*, UINT32, wgi::GameControllerSwitchPosition*, UINT32, DOUBLE*, UINT64*);
static WgiPadFn wgi_pad = nullptr;
static WgiRawFn wgi_raw = nullptr;
static Releases wgi_pad_release, wgi_raw_release;
static Rest wgi_rest[16];
static HRESULT STDMETHODCALLTYPE quiet_wgi_pad(void* self, wgi::GamepadReading* out) {
    auto result = wgi_pad(self, out);
    if (FAILED(result) || !out) return result;
    if (wgi_pad_release.of(self).quiet(out->Buttons != 0 || out->LeftTrigger > .15 || out->RightTrigger > .15)) {
        auto when = out->Timestamp; *out = {}; out->Timestamp = when;
    }
    return result;
}
static HRESULT STDMETHODCALLTYPE quiet_wgi_raw(void* self, UINT32 nb, boolean* buttons, UINT32 ns, wgi::GameControllerSwitchPosition* switches, UINT32 na, DOUBLE* axes, UINT64* when) {
    auto result = wgi_raw(self, nb, buttons, ns, switches, na, axes, when);
    if (FAILED(result)) return result;
    bool pressed = false;
    for (UINT32 i = 0; buttons && i < nb; ++i) pressed |= buttons[i] != 0;
    if (!wgi_raw_release.of(self).quiet(pressed)) {
        for (UINT32 i = 0; axes && i < na && i < 16; ++i) wgi_rest[i].see(axes[i]);
        return result;
    }
    for (UINT32 i = 0; buttons && i < nb; ++i) buttons[i] = 0;
    for (UINT32 i = 0; switches && i < ns; ++i) switches[i] = wgi::GameControllerSwitchPosition_Center;
    for (UINT32 i = 0; axes && i < na; ++i) axes[i] = i < 16 ? wgi_rest[i].value() : .5;
    return result;
}
// The methods live in the objects: one connected controller is needed to find them.
template<typename Statics, typename Item, typename View> static void* wgi_first(const wchar_t* name, HRESULT (STDMETHODCALLTYPE Statics::*list)(View**)) {
    auto combase = GetModuleHandleW(L"combase.dll");
    auto factory = combase ? reinterpret_cast<decltype(&RoGetActivationFactory)>(GetProcAddress(combase, "RoGetActivationFactory")) : nullptr;
    auto string = combase ? reinterpret_cast<decltype(&WindowsCreateStringReference)>(GetProcAddress(combase, "WindowsCreateStringReference")) : nullptr;
    HSTRING_HEADER header{}; HSTRING text{}; Statics* statics = nullptr; View* view = nullptr; void* method = nullptr;
    if (!factory || !string || FAILED(string(name, UINT32(wcslen(name)), &header, &text))
        || FAILED(factory(text, __uuidof(Statics), reinterpret_cast<void**>(&statics))) || !statics) return nullptr;
    if (SUCCEEDED((statics->*list)(&view)) && view) {
        unsigned count = 0; Item* item = nullptr;
        if (SUCCEEDED(view->get_Size(&count)) && count && SUCCEEDED(view->GetAt(0, &item)) && item) {
            constexpr int slot = std::is_same<Statics, wgi::IGamepadStatics>::value ? 8 : 13;
            method = (*reinterpret_cast<void***>(item))[slot];
            item->Release();
        }
        view->Release();
    }
    statics->Release();
    return method;
}
static void wgi_hooks() {
    if ((wgi_pad && wgi_raw) || !GetModuleHandleW(L"Windows.Gaming.Input.dll")) return;
    static bool apartment = false;
    if (!apartment) {
        auto start = reinterpret_cast<decltype(&RoInitialize)>(GetProcAddress(GetModuleHandleW(L"combase.dll"), "RoInitialize"));
        if (!start) return;
        start(RO_INIT_MULTITHREADED); apartment = true;
    }
    if (!wgi_pad) if (auto m = wgi_first<wgi::IGamepadStatics, wgi::IGamepad>(L"Windows.Gaming.Input.Gamepad", &wgi::IGamepadStatics::get_Gamepads))
        if (pin(m)) quiet_hook<WgiPadFn>(m, quiet_wgi_pad, &wgi_pad);
    if (!wgi_raw) if (auto m = wgi_first<wgi::IRawGameControllerStatics, wgi::IRawGameController>(L"Windows.Gaming.Input.RawGameController", &wgi::IRawGameControllerStatics::get_RawGameControllers))
        if (pin(m)) quiet_hook<WgiRawFn>(m, quiet_wgi_raw, &wgi_raw);
}

/* ---------------------------------------------------------------- GameInput */
// Slots 4, 5 and 6 (current, next, previous) are the same in every version of IGameInput. The
// reading itself is only opened through the two versions whose layout is known here.
using GiCurrentFn = HRESULT (STDMETHODCALLTYPE*)(void*, unsigned, void*, IUnknown**);
using GiNextFn = HRESULT (STDMETHODCALLTYPE*)(void*, IUnknown*, unsigned, void*, IUnknown**);
struct GiState { UINT32 buttons; float lt, rt, lx, ly, rx, ry; };
static constexpr HRESULT GI_NO_READING = HRESULT(0x838A0003), GI_TOO_OLD = HRESULT(0x838A0004);
static GiCurrentFn gi_current[2]; static GiNextFn gi_next[2];
static Releases gi_release;
static std::atomic<bool> gi_skip{false};
static SRWLOCK gi_lock = SRWLOCK_INIT;
static IUnknown* gi_rest[2];
static bool gi_controller(unsigned kind) { return (kind & ~0x30u) != 0; } // not just keyboard (0x10) and mouse (0x20)
// 1: something is pressed; 0: untouched; -1: this version is unknown.
static int gi_pressed(IUnknown* reading) {
    static const struct { GUID id; int slot; } known[] = {
        {{0xC81C4CDE, 0xED1A, 0x4631, {0xA3, 0x0F, 0xC5, 0x56, 0xA6, 0x24, 0x1A, 0x1F}}, 18},
        {{0x2156947A, 0xE1FA, 0x4DE0, {0xA3, 0x0B, 0xD8, 0x12, 0x93, 0x1D, 0xBD, 0x8D}}, 22},
    };
    for (auto& k : known) {
        void* typed = nullptr;
        if (FAILED(reading->QueryInterface(k.id, &typed)) || !typed) continue;
        GiState s{};
        bool ok = reinterpret_cast<bool (STDMETHODCALLTYPE*)(void*, GiState*)>((*static_cast<void***>(typed))[k.slot])(typed, &s);
        static_cast<IUnknown*>(typed)->Release();
        if (!ok) return -1;
        auto away = [](float v) { return v > .25f || v < -.25f; };
        return s.buttons || s.lt > .15f || s.rt > .15f || away(s.lx) || away(s.ly) || away(s.rx) || away(s.ry) ? 1 : 0;
    }
    return -1;
}
template<int V> static HRESULT STDMETHODCALLTYPE quiet_gi_current(void* self, unsigned kind, void* device, IUnknown** out) {
    auto result = gi_current[V](self, kind, device, out);
    if (FAILED(result) || !out || !*out || !gi_controller(kind)) return result;
    auto pressed = gi_pressed(*out);
    if (!gi_release.of(device).quiet(pressed == 1)) {
        if (pressed == 0) {
            // GameInput hands out the same reading until something changes: giving the last
            // untouched one again is exactly what a controller left alone looks like.
            (*out)->AddRef();
            AcquireSRWLockExclusive(&gi_lock); auto old = gi_rest[V]; gi_rest[V] = *out; ReleaseSRWLockExclusive(&gi_lock);
            if (old) old->Release();
        }
        return result;
    }
    gi_skip.store(true);
    (*out)->Release(); *out = nullptr;
    AcquireSRWLockShared(&gi_lock); if (gi_rest[V]) { *out = gi_rest[V]; (*out)->AddRef(); } ReleaseSRWLockShared(&gi_lock);
    return *out ? S_OK : GI_NO_READING;
}
template<int V> static HRESULT STDMETHODCALLTYPE quiet_gi_next(void* self, IUnknown* reference, unsigned kind, void* device, IUnknown** out) {
    if (gi_controller(kind)) {
        if (menu_flag()) { gi_skip.store(true); if (out) *out = nullptr; return GI_NO_READING; }
        // What was pressed in the menu is still in the history: the game starts from now.
        if (gi_skip.exchange(false)) { if (out) *out = nullptr; return GI_TOO_OLD; }
    }
    return gi_next[V](self, reference, kind, device, out);
}
static void gi_hooks() {
    static bool done[2];
    static const wchar_t* names[2] = {L"GameInput.dll", L"GameInputRedist.dll"};
    for (int v = 0; v < 2; ++v) {
        if (done[v]) continue;
        auto module = GetModuleHandleW(names[v]);
        if (!module) continue;
        done[v] = true;
        IUnknown* input = nullptr;
        if (auto create = reinterpret_cast<HRESULT (WINAPI*)(IUnknown**)>(GetProcAddress(module, "GameInputCreate"))) create(&input);
        if (!input) continue;
        auto table = *reinterpret_cast<void***>(input);
        if (pin(table[4]) && pin(table[5])) {
            if (v == 0) { quiet_hook<GiCurrentFn>(table[4], quiet_gi_current<0>, &gi_current[0]); quiet_hook<GiNextFn>(table[5], quiet_gi_next<0>, &gi_next[0]); }
            else { quiet_hook<GiCurrentFn>(table[4], quiet_gi_current<1>, &gi_current[1]); quiet_hook<GiNextFn>(table[5], quiet_gi_next<1>, &gi_next[1]); }
        }
        // The reference is kept on purpose: it is the same singleton the game uses.
    }
}

/* ---------------------------------------------------------------- raw input and the keyboard */
static decltype(&GetRawInputData) raw_data = nullptr;
static decltype(&GetRawInputBuffer) raw_buffer = nullptr;
static UINT WINAPI quiet_raw_data(HRAWINPUT input, UINT command, LPVOID data, PUINT size, UINT header) {
    auto result = raw_data(input, command, data, size, header);
    // Raw reports have no common layout to ask "is it pressed?": they stay quiet a little longer.
    if (command != RID_INPUT || !data || result == UINT(-1)) return result;
    if (!menu_flag() && GetTickCount64() - last_menu.load() > AFTER_MENU_MS) return result;
    SetLastError(ERROR_INVALID_HANDLE); return UINT(-1);
}
static UINT WINAPI quiet_raw_buffer(PRAWINPUT data, PUINT size, UINT header) {
    auto result = raw_buffer(data, size, header);
    return data && result != UINT(-1) && menu_flag() ? 0 : result; // already taken out of the queue
}
