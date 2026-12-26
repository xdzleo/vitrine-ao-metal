#include "policy.h"
#include "MinHook.h"
#include <atomic>
#include <type_traits>
#include "quiet.h"

static VitrineBackground* state = nullptr;
static std::atomic<bool> ready{false}, owner_alive{false};
static decltype(&GetForegroundWindow) real_foreground = &GetForegroundWindow;
static decltype(&GetActiveWindow) real_active = nullptr;
static decltype(&GetFocus) real_focus = nullptr;
static decltype(&GetAsyncKeyState) real_async_key = nullptr;
static decltype(&GetKeyState) real_key = nullptr;
static decltype(&GetKeyboardState) real_keyboard = nullptr;
static decltype(&SetForegroundWindow) real_set_foreground = nullptr;
static decltype(&SetFocus) real_set_focus = nullptr;
static decltype(&SetActiveWindow) real_set_active = nullptr;
static decltype(&SetCursorPos) real_cursor = nullptr;
static decltype(&ClipCursor) real_clip = nullptr;
static decltype(&ShowWindow) real_show = nullptr;
static decltype(&DefWindowProcW) real_def_w = nullptr;
static decltype(&DefWindowProcA) real_def_a = nullptr;
static SRWLOCK clip_lock = SRWLOCK_INIT;
static RECT owned_clip{};
static bool owns_clip = false;
static constexpr wchar_t PREVIOUS_PROC[] = L"Vitrine.Background.PreviousProc.v1";

static HWND game_window() {
    return state ? reinterpret_cast<HWND>(static_cast<uintptr_t>(InterlockedCompareExchange64(
        reinterpret_cast<volatile LONG64*>(&state->window), 0, 0))) : nullptr;
}
// `enabled`: bit 0, play without the focus (another person at the other screen); bit 1, the
// LIGHT mode asked for by the dashboard: only the controller readers are hooked, never the
// window, the focus or the cursor.
static LONG asked() { return state ? InterlockedCompareExchange(&state->enabled, 0, 0) : 0; }
static bool configured() {
    return ready.load() && owner_alive.load() && (asked() & 1) && fresh_lease(state);
}
// All spoofing is local to this game. The actual Windows foreground is never changed.
// ANY OTHER PROGRAM IN FRONT IS "THE OTHER SCREEN", WHEREVER ITS WINDOW IS. The first rule
// compared monitors, and a program started from the other screen is born on the primary
// one, which is this game's: for the instant before the dashboard carried that window
// away, the game was told it had lost the focus, left fullscreen and came back. That was
// the flicker and the frame drop on every program the other person opened. The Start
// menu and the search panel, which cannot be moved, did the same for as long as they
// stayed open. Only the dashboard itself in front ends the pretence here: it turns
// `enabled` off when its menu is asked for, and its other windows are meant to be used.
static std::atomic<bool> last_two{false};
static bool two_screens() {
    if (!configured()) { last_two.store(false); return false; }
    HWND window = game_window(), foreground = real_foreground();
    DWORD pid = 0;
    if (!window || !IsWindow(window) || IsIconic(window)) { last_two.store(false); return false; }
    // Windows has no foreground window for an instant on every switch between two programs
    // of the other screen. Answering "focus lost" there paused the game on each Alt+Tab.
    if (!foreground) return last_two.load();
    GetWindowThreadProcessId(foreground, &pid);
    bool now = pid != GetCurrentProcessId() && pid != state->owner_pid;
    last_two.store(now);
    return now;
}
// THE DASHBOARD'S MENU OVER A FULLSCREEN GAME. An exclusive-fullscreen game that loses
// the focus leaves fullscreen and re-enters it when it comes back: two flickers and a
// pause on every menu. While the dashboard says its window is open (`menu`), and the
// real foreground is the dashboard itself, this game keeps believing it is focused and
// never leaves fullscreen. Any other program in front ends the pretence at once.
static bool menu_flag() {
    return ready.load() && owner_alive.load() && state
        && InterlockedCompareExchange(&state->menu, 0, 0) && fresh_lease(state);
}
static bool menu() {
    // 1: the game must also keep believing it is focused; 2: only the controller goes quiet.
    if (!menu_flag() || (InterlockedCompareExchange(&state->menu, 0, 0) & 3) != 1) return false;
    HWND window = game_window(), foreground = real_foreground();
    if (!window || !IsWindow(window) || IsIconic(window)) return false;
    // No foreground at all happens in the middle of the handoff to the dashboard.
    if (!foreground) return true;
    DWORD pid = 0; GetWindowThreadProcessId(foreground, &pid);
    return pid == state->owner_pid;
}
static bool two_screens();
static bool background() { return two_screens() || menu(); }
static bool own_window(HWND window) {
    DWORD pid = 0; GetWindowThreadProcessId(window, &pid); return pid == GetCurrentProcessId();
}
static HWND WINAPI fake_foreground() { return background() ? game_window() : real_foreground(); }
static HWND WINAPI fake_active() { return background() ? game_window() : real_active(); }
static HWND WINAPI fake_focus() { return background() ? game_window() : real_focus(); }
// Typing or clicking in the desktop must not become keyboard/mouse input in the game.
static SHORT WINAPI fake_async_key(int key) { return background() || menu_flag() ? 0 : real_async_key(key); }
static SHORT WINAPI fake_key(int key) { return background() ? 0 : real_key(key); }
static BOOL WINAPI fake_keyboard(PBYTE keys) {
    if (!background() || !keys) return real_keyboard(keys);
    ZeroMemory(keys, 256); return TRUE;
}
static BOOL WINAPI fake_set_foreground(HWND window) {
    return background() && own_window(window) ? TRUE : real_set_foreground(window);
}
static HWND WINAPI fake_set_focus(HWND window) {
    return background() && own_window(window) ? game_window() : real_set_focus(window);
}
static HWND WINAPI fake_set_active(HWND window) {
    return background() && own_window(window) ? game_window() : real_set_active(window);
}
// With the mode on, the mouse belongs to the person at the other screen even while this
// game holds the real focus: a game that recentres or confines the cursor on every frame
// would drag it back to this screen. The dashboard keeps the cursor out from the outside.
static bool full_mode();
static bool hands_off() { return background() || (full_mode() && owner_alive.load() && fresh_lease(state)); }
static BOOL WINAPI fake_cursor(int x, int y) { return hands_off() ? TRUE : real_cursor(x, y); }
static BOOL WINAPI fake_clip(const RECT* rect) {
    if (hands_off() && rect) return TRUE;
    auto result = real_clip(rect);
    if (result) {
        AcquireSRWLockExclusive(&clip_lock);
        owns_clip = rect != nullptr;
        if (rect) owned_clip = *rect;
        ReleaseSRWLockExclusive(&clip_lock);
    }
    return result;
}
static void release_game_clip() {
    AcquireSRWLockExclusive(&clip_lock);
    RECT requested = owned_clip; bool owned = owns_clip; owns_clip = false;
    ReleaseSRWLockExclusive(&clip_lock);
    RECT current{};
    // Never release a clipping rectangle subsequently installed by the desktop app.
    if (owned && GetClipCursor(&current) && EqualRect(&requested, &current)) real_clip(nullptr);
}
static BOOL WINAPI fake_show(HWND window, int command) {
    if (background() && own_window(window)) {
        if (command == SW_MINIMIZE || command == SW_SHOWMINIMIZED || command == SW_FORCEMINIMIZE) return IsWindowVisible(window);
        if (command == SW_SHOW || command == SW_RESTORE || command == SW_SHOWNORMAL || command == SW_SHOWMAXIMIZED)
            command = SW_SHOWNOACTIVATE;
    }
    return real_show(window, command);
}
// The engine receives the activation message, but DefWindowProc must not turn
// that message into a real SetFocus inside win32u (which bypasses user32 hooks).
static bool synthetic_activation(HWND window, UINT message) {
    return background() && window == game_window()
        && (message == WM_ACTIVATE || message == WM_SETFOCUS || message == WM_KILLFOCUS);
}
static LRESULT WINAPI fake_def_w(HWND window, UINT message, WPARAM w, LPARAM l) {
    return synthetic_activation(window, message) ? 0 : real_def_w(window, message, w, l);
}
static LRESULT WINAPI fake_def_a(HWND window, UINT message, WPARAM w, LPARAM l) {
    return synthetic_activation(window, message) ? 0 : real_def_a(window, message, w, l);
}

static LRESULT CALLBACK game_proc(HWND window, UINT message, WPARAM w, LPARAM l) {
    auto previous = reinterpret_cast<WNDPROC>(GetPropW(window, PREVIOUS_PROC));
    if (!previous) return DefWindowProcW(window, message, w, l);
    if (window == game_window() && background()) {
        switch (message) {
        case WM_ACTIVATE: if (LOWORD(w) == WA_INACTIVE) { w = WA_ACTIVE; l = 0; } break;
        case WM_ACTIVATEAPP: w = TRUE; break;
        case WM_NCACTIVATE: w = TRUE; break;
        case WM_KILLFOCUS: return 0;
        case WM_KEYDOWN: case WM_KEYUP: case WM_CHAR: case WM_SYSKEYDOWN: case WM_SYSKEYUP: case WM_SYSCHAR:
        case WM_MOUSEMOVE: case WM_LBUTTONDOWN: case WM_LBUTTONUP: case WM_RBUTTONDOWN: case WM_RBUTTONUP:
        case WM_MBUTTONDOWN: case WM_MBUTTONUP: case WM_MOUSEWHEEL: case WM_MOUSEHWHEEL:
        case WM_XBUTTONDOWN: case WM_XBUTTONUP: return 0;
        case WM_INPUT: {
            RAWINPUTHEADER header{}; UINT bytes = sizeof(header);
            if (GetRawInputData(reinterpret_cast<HRAWINPUT>(l), RID_HEADER, &header, &bytes, sizeof(header)) != UINT(-1)
                && (header.dwType == RIM_TYPEKEYBOARD || header.dwType == RIM_TYPEMOUSE))
                return DefWindowProcW(window, message, w, l);
            break;
        }
        }
    }
    // CallWindowProcW handles ANSI procedures through Windows' conversion thunk.
    auto result = CallWindowProcW(previous, window, message, w, l);
    if (message == WM_NCDESTROY) RemovePropW(window, PREVIOUS_PROC);
    return result;
}
static bool subclass(HWND window) {
    if (!IsWindow(window) || !own_window(window)) return false;
    if (GetPropW(window, PREVIOUS_PROC)) return true;
    auto previous = GetWindowLongPtrW(window, GWLP_WNDPROC);
    if (!previous || !SetPropW(window, PREVIOUS_PROC, reinterpret_cast<HANDLE>(previous))) return false;
    SetLastError(0);
    auto replaced = SetWindowLongPtrW(window, GWLP_WNDPROC, reinterpret_cast<LONG_PTR>(game_proc));
    if (!replaced && GetLastError()) { RemovePropW(window, PREVIOUS_PROC); return false; }
    if (replaced) SetPropW(window, PREVIOUS_PROC, reinterpret_cast<HANDLE>(replaced));
    return true;
}
template<typename T> static bool user_hook(const char* name, T replacement, T* original) {
    auto address = GetProcAddress(GetModuleHandleW(L"user32.dll"), name);
    return address && MH_CreateHook(reinterpret_cast<void*>(address), reinterpret_cast<void*>(replacement),
        reinterpret_cast<void**>(original)) == MH_OK;
}

using XInputEnableFn = void (WINAPI*)(BOOL);
struct XInputHook {
    XInputEnableFn original{};
    std::atomic<bool> requested{true};
    bool installed = false;
};
static XInputHook xinput[5];
template<int I> static void WINAPI keep_xinput(BOOL enabled) {
    xinput[I].requested.store(enabled != FALSE);
    xinput[I].original(enabled || background());
}
// While the menu is open the game reads a connected, untouched controller: the buttons
// pressed in the menu must not also play the game. The flag is read on every call, so
// there is no window between the dashboard opening and the game going quiet.
using XInputStateFn = DWORD (WINAPI*)(DWORD, void*);
struct StateHook { XInputStateFn original{}; bool installed = false; Release release[4]; };
static StateHook xstate[5][2];
template<int I, int J> static DWORD WINAPI quiet_state(DWORD user, void* out) {
    auto result = xstate[I][J].original(user, out);
    // XINPUT_STATE: packet number (4 bytes), then the 12-byte XINPUT_GAMEPAD.
    if (result != ERROR_SUCCESS || !out) return result;
    auto pad = static_cast<BYTE*>(out) + 4;
    bool pressed = *reinterpret_cast<WORD*>(pad) || pad[2] > 30 || pad[3] > 30;
    if (xstate[I][J].release[user & 3].quiet(pressed)) ZeroMemory(pad, 12);
    return result;
}
using XInputKeyFn = DWORD (WINAPI*)(DWORD, DWORD, void*);
static XInputKeyFn xkey[5];
template<int I> static DWORD WINAPI quiet_key(DWORD user, DWORD reserved, void* out) {
    auto result = xkey[I](user, reserved, out);
    for (int n = 0; menu_flag() && result == ERROR_SUCCESS && n < 64; ++n) result = xkey[I](user, reserved, out);
    // A button still down when the menu closes would arrive here as a fresh press.
    static Release release[4];
    return release[user & 3].quiet(result == ERROR_SUCCESS) && result == ERROR_SUCCESS ? ERROR_EMPTY : result;
}
static const XInputStateFn quiet_states[5][2] = {
    {quiet_state<0, 0>, quiet_state<0, 1>}, {quiet_state<1, 0>, quiet_state<1, 1>}, {quiet_state<2, 0>, quiet_state<2, 1>},
    {quiet_state<3, 0>, quiet_state<3, 1>}, {quiet_state<4, 0>, quiet_state<4, 1>},
};
static LONG state_hooks(const wchar_t* const* names) {
    LONG installed = 0;
    for (int i = 0; i < 5; ++i) {
        auto module = GetModuleHandleW(names[i]);
        if (!module) continue;
        static const XInputKeyFn quiet_keys[5] = {quiet_key<0>, quiet_key<1>, quiet_key<2>, quiet_key<3>, quiet_key<4>};
        if (auto key = reinterpret_cast<void*>(GetProcAddress(module, "XInputGetKeystroke")); key && !xkey[i] && pin(key)) quiet_hook<XInputKeyFn>(key, quiet_keys[i], &xkey[i]);
        // XInputGetState by name; ordinal 100 is the undocumented XInputGetStateEx (1.3 and 1.4).
        const char* exports[2] = {"XInputGetState", MAKEINTRESOURCEA(100)};
        for (int j = 0; j < 2; ++j) {
            if (xstate[i][j].installed) { ++installed; continue; }
            auto address = GetProcAddress(module, exports[j]);
            if (!address) continue;
            HMODULE pinned{};
            if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
                reinterpret_cast<LPCWSTR>(address), &pinned)) continue;
            HooksTurn turn;
            if (MH_CreateHook(reinterpret_cast<void*>(address), reinterpret_cast<void*>(quiet_states[i][j]),
                reinterpret_cast<void**>(&xstate[i][j].original)) == MH_OK) {
                if (MH_EnableHook(reinterpret_cast<void*>(address)) == MH_OK) { xstate[i][j].installed = true; ++installed; }
                else MH_RemoveHook(reinterpret_cast<void*>(address));
            }
        }
    }
    return installed;
}
static std::atomic<bool> whole{false}; // the full mode is installed, not just the readers
static std::atomic<LONG> readers{0};
static void xinput_hooks() {
    const wchar_t* names[] = {L"xinput1_4.dll", L"xinput1_3.dll", L"xinput9_1_0.dll", L"xinput1_2.dll", L"xinput1_1.dll"};
    if (state) readers.store(state_hooks(names));
    XInputEnableFn replacements[] = {keep_xinput<0>, keep_xinput<1>, keep_xinput<2>, keep_xinput<3>, keep_xinput<4>};
    for (int i = 0; i < 5; ++i) {
        if (xinput[i].installed) continue;
        auto module = GetModuleHandleW(names[i]);
        auto address = module ? GetProcAddress(module, "XInputEnable") : nullptr;
        if (!address) continue;
        // Keep the trampoline's module resident even if the engine calls FreeLibrary.
        HMODULE pinned{};
        if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
            reinterpret_cast<LPCWSTR>(address), &pinned)) continue;
        HooksTurn turn;
        if (MH_CreateHook(reinterpret_cast<void*>(address), reinterpret_cast<void*>(replacements[i]),
            reinterpret_cast<void**>(&xinput[i].original)) == MH_OK) {
            if (MH_EnableHook(reinterpret_cast<void*>(address)) == MH_OK) xinput[i].installed = true;
            else MH_RemoveHook(reinterpret_cast<void*>(address));
        }
    }
}
// RAW INPUT. A game that reads its controller through WM_INPUT stops receiving it the
// moment it loses the focus, unless the registration asked for RIDEV_INPUTSINK. Joysticks
// and gamepads get that flag here; keyboards and mice never do (the other person's typing
// must not reach the game, and `game_proc` drops what a game registered that way itself).
static decltype(&RegisterRawInputDevices) real_register_raw = nullptr;
static bool full_mode() { return ready.load() && (asked() & 1); }
static bool pad_usage(const RAWINPUTDEVICE& device) {
    return device.usUsagePage == 1 && (device.usUsage == 4 || device.usUsage == 5 || device.usUsage == 8)
        && !(device.dwFlags & (RIDEV_REMOVE | RIDEV_PAGEONLY));
}
static bool sink(RAWINPUTDEVICE& device) {
    if (!pad_usage(device) || (device.dwFlags & (RIDEV_INPUTSINK | RIDEV_EXINPUTSINK))) return false;
    if (!device.hwndTarget) device.hwndTarget = game_window();
    if (!device.hwndTarget) return false;
    device.dwFlags |= RIDEV_INPUTSINK;
    return true;
}
static BOOL WINAPI fake_register_raw(PCRAWINPUTDEVICE devices, UINT count, UINT size) {
    RAWINPUTDEVICE copy[32];
    if (!full_mode() || !devices || !count || count > 32 || size != sizeof(RAWINPUTDEVICE))
        return real_register_raw(devices, count, size);
    bool changed = false;
    for (UINT i = 0; i < count; ++i) { copy[i] = devices[i]; changed |= sink(copy[i]); }
    if (changed && real_register_raw(copy, count, size)) return TRUE;
    return real_register_raw(devices, count, size);
}
// What the game registered before this DLL arrived.
static void sink_registered() {
    RAWINPUTDEVICE devices[32]; UINT count = 32;
    auto got = GetRegisteredRawInputDevices(devices, &count, sizeof(RAWINPUTDEVICE));
    if (got == UINT(-1) || !got || got > 32) return;
    for (UINT i = 0; i < got; ++i) if (sink(devices[i])) real_register_raw(&devices[i], 1, sizeof(RAWINPUTDEVICE));
}

// DIRECTINPUT. A device acquired with DISCL_FOREGROUND is lost when the window loses the
// real focus, and that check lives in the kernel: no user32 answer changes it. So
// controllers (never the keyboard or the mouse) are moved to DISCL_BACKGROUND, both when
// the game asks for the level and, for devices created before this DLL arrived, the first
// time a read fails while the other screen is in use. A keyboard or mouse that the game
// itself opened in the background reads as untouched while this game is in the background.
struct DiCaps { DWORD size, flags, type, axes, buttons, povs, period, resolution, firmware, hardware, driver; };
using DiPlainFn = HRESULT (STDMETHODCALLTYPE*)(void*);
using DiCapsFn = HRESULT (STDMETHODCALLTYPE*)(void*, DiCaps*);
using DiStateFn = HRESULT (STDMETHODCALLTYPE*)(void*, DWORD, void*);
using DiDataFn = HRESULT (STDMETHODCALLTYPE*)(void*, DWORD, void*, DWORD*, DWORD);
using DiLevelFn = HRESULT (STDMETHODCALLTYPE*)(void*, HWND, DWORD);
static DiPlainFn di_acquire[2], di_poll[2];
static DiStateFn di_state[2];
static DiDataFn di_data[2];
static DiLevelFn di_level[2];
static std::atomic<ULONGLONG> di_retry{0};
static constexpr DWORD DI_FOREGROUND = 4, DI_BACKGROUND = 8, DI_NONEXCLUSIVE = 2;
static void** di_table(void* device) { return *static_cast<void***>(device); }
// 1: keyboard or mouse; 0: anything else (a controller); -1: unknown, left alone.
static int di_kind(void* device) {
    DiCaps caps{}; caps.size = sizeof(caps);
    if (FAILED(reinterpret_cast<DiCapsFn>(di_table(device)[3])(device, &caps))) return -1;
    auto type = caps.type & 0xFF;
    return type == 0x12 || type == 0x13 ? 1 : 0;
}
static bool di_lost(HRESULT result) {
    return result == HRESULT(0x8007001E) || result == HRESULT(0x8007000C) || result == HRESULT(0x80070005);
}
template<int V> static bool di_rescue(void* device) {
    if (!two_screens() || GetTickCount64() < di_retry.load() || di_kind(device) != 0) return false;
    auto window = game_window();
    auto level = di_level[V] ? di_level[V] : di_level[0];
    auto acquire = di_acquire[V] ? di_acquire[V] : di_acquire[0];
    if (!window || !level || !acquire) return false;
    reinterpret_cast<DiPlainFn>(di_table(device)[8])(device);
    if (SUCCEEDED(level(device, window, DI_BACKGROUND | DI_NONEXCLUSIVE)) && SUCCEEDED(acquire(device))) return true;
    // A device that cannot be moved is not asked again on every frame.
    di_retry.store(GetTickCount64() + 1000);
    return false;
}
template<int V> static HRESULT STDMETHODCALLTYPE di_fake_level(void* device, HWND window, DWORD flags) {
    if (full_mode() && (flags & DI_FOREGROUND) && di_kind(device) == 0) {
        auto result = di_level[V](device, window, (flags & ~DI_FOREGROUND) | DI_BACKGROUND);
        if (SUCCEEDED(result)) return result;
    }
    return di_level[V](device, window, flags);
}
template<int V> static HRESULT STDMETHODCALLTYPE di_fake_acquire(void* device) {
    auto result = di_acquire[V](device);
    return di_lost(result) && di_rescue<V>(device) ? S_OK : result;
}
template<int V> static HRESULT STDMETHODCALLTYPE di_fake_poll(void* device) {
    auto result = di_poll[V](device);
    return di_lost(result) && di_rescue<V>(device) ? di_poll[V](device) : result;
}
// A controller in one of the two standard formats (DIJOYSTATE, DIJOYSTATE2): eight axes, four
// hats, then the buttons. In a format of the game's own nobody knows where the middle is, and
// the answer is the one every game already handles: the device is not acquired.
struct DiRange { DWORD size, header, object, how; LONG low, high; };
using DiPropertyFn = HRESULT (STDMETHODCALLTYPE*)(void*, const GUID&, void*);
static Rest di_rest[8];
static Releases di_release;
static bool di_axis(void* device, int i, LONG& low, LONG& high) {
    DiRange range{sizeof(DiRange), 16, DWORD(i * 4), 1, 0, 0}; // DIPH_BYOFFSET, DIPROP_RANGE
    if (FAILED(reinterpret_cast<DiPropertyFn>(di_table(device)[5])(device, *reinterpret_cast<const GUID*>(4), &range)) || range.high <= range.low) return false;
    low = range.low; high = range.high; return true;
}
static HRESULT di_quiet(void* device, DWORD bytes, void* out, HRESULT result) {
    bool standard = bytes == 80 || bytes == 272;
    auto axes = static_cast<LONG*>(out); auto hats = reinterpret_cast<DWORD*>(axes + 8); auto buttons = reinterpret_cast<BYTE*>(hats + 4);
    bool pressed = false;
    for (DWORD i = 0; standard && i < (bytes == 80 ? 32u : 128u); ++i) pressed |= (buttons[i] & 0x80) != 0;
    bool quiet = di_release.of(device).quiet(pressed);
    if (!quiet && !standard) return result;
    static std::atomic<unsigned> reads{0};
    if (!quiet && reads++ % 16) return result; // the resting place is learned from a few reads
    if (!standard) return HRESULT(0x8007001E);
    for (int i = 0; i < 8; ++i) {
        LONG low, high;
        if (!di_axis(device, i, low, high)) continue;
        double span = double(high) - low;
        if (!quiet) di_rest[i].see((double(axes[i]) - low) / span);
        else axes[i] = low + LONG(span * di_rest[i].value());
    }
    if (quiet) { for (int i = 0; i < 4; ++i) hats[i] = DWORD(-1); ZeroMemory(buttons, bytes - 48); }
    return result;
}
template<int V> static HRESULT STDMETHODCALLTYPE di_fake_state(void* device, DWORD bytes, void* out) {
    auto result = di_state[V](device, bytes, out);
    if (di_lost(result)) return di_rescue<V>(device) ? di_state[V](device, bytes, out) : result;
    if (FAILED(result) || !out || !bytes) return result;
    if (bytes == 256 || bytes == 16 || bytes == 20) { // the standard keyboard and mouse
        if ((background() || menu_flag()) && di_kind(device) == 1) ZeroMemory(out, bytes);
        return result;
    }
    auto kind = di_kind(device);
    if (kind == 1) { if (background() || menu_flag()) ZeroMemory(out, bytes); return result; }
    return kind == 0 ? di_quiet(device, bytes, out, result) : result;
}
static bool di_first_after(void* device) {
    static Releases seen;
    auto& mine = seen.of(device); auto last = last_menu.load();
    return last && mine.done.exchange(GetTickCount64()) < last && GetTickCount64() - last < 60000;
}
template<int V> static HRESULT STDMETHODCALLTYPE di_fake_data(void* device, DWORD bytes, void* out, DWORD* count, DWORD flags) {
    auto result = di_data[V](device, bytes, out, count, flags);
    if (di_lost(result)) return di_rescue<V>(device) ? di_data[V](device, bytes, out, count, flags) : result;
    if (FAILED(result) || !count) return result;
    if (menu_flag()) { *count = 0; return result; }
    if (background() && di_kind(device) == 1) *count = 0;
    // What was pressed in the menu is still in the device's queue: it is emptied, and "some
    // events were lost" (DI_BUFFEROVERFLOW) makes the game ask for the whole state.
    else if (di_first_after(device)) {
        DWORD all = INFINITE; di_data[V](device, bytes, nullptr, &all, 0);
        *count = 0; return HRESULT(1);
    }
    return result;
}
template<typename T> static void di_hook(void* target, T replacement, T* original) {
    // The ANSI and Unicode devices share most of their code: the second request for the
    // same address is refused by MinHook and the first hook serves both.
    HooksTurn turn;
    if (MH_CreateHook(target, reinterpret_cast<void*>(replacement), reinterpret_cast<void**>(original)) != MH_OK) { *original = nullptr; return; }
    if (MH_EnableHook(target) != MH_OK) { MH_RemoveHook(target); *original = nullptr; }
}
template<int V> static void di_install(void** table) {
    di_hook<DiPlainFn>(table[7], di_fake_acquire<V>, &di_acquire[V]);
    di_hook<DiStateFn>(table[9], di_fake_state<V>, &di_state[V]);
    di_hook<DiDataFn>(table[10], di_fake_data<V>, &di_data[V]);
    di_hook<DiLevelFn>(table[13], di_fake_level<V>, &di_level[V]);
    di_hook<DiPlainFn>(table[25], di_fake_poll<V>, &di_poll[V]);
}
static bool di_done = false;
static void dinput_hooks() {
    if (di_done) return;
    auto module = GetModuleHandleW(L"dinput8.dll");
    if (!module) return;
    di_done = true;
    using CreateFn = HRESULT (WINAPI*)(HINSTANCE, DWORD, const GUID&, void**, void*);
    using DeviceFn = HRESULT (STDMETHODCALLTYPE*)(void*, const GUID&, void**, void*);
    auto create = reinterpret_cast<CreateFn>(GetProcAddress(module, "DirectInput8Create"));
    HMODULE pinned{};
    if (!create || !GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
        reinterpret_cast<LPCWSTR>(create), &pinned)) return;
    // IID_IDirectInput8W, IID_IDirectInput8A and GUID_SysKeyboard, which exists on every PC.
    static const GUID interfaces[2] = {
        {0xBF798031, 0x483A, 0x4DA2, {0xAA, 0x99, 0x5D, 0x64, 0xED, 0x36, 0x97, 0x00}},
        {0xBF798030, 0x483A, 0x4DA2, {0xAA, 0x99, 0x5D, 0x64, 0xED, 0x36, 0x97, 0x00}},
    };
    static const GUID keyboard = {0x6F1D2B61, 0xD5A0, 0x11CF, {0xBF, 0xC7, 0x44, 0x45, 0x53, 0x54, 0x00, 0x00}};
    for (int v = 0; v < 2; ++v) {
        void* input = nullptr; void* device = nullptr;
        if (FAILED(create(GetModuleHandleW(nullptr), 0x0800, interfaces[v], &input, nullptr)) || !input) continue;
        if (SUCCEEDED(reinterpret_cast<DeviceFn>(di_table(input)[3])(input, keyboard, &device, nullptr)) && device) {
            if (v == 0) di_install<0>(di_table(device)); else di_install<1>(di_table(device));
            reinterpret_cast<DiPlainFn>(di_table(device)[2])(device);
        }
        reinterpret_cast<DiPlainFn>(di_table(input)[2])(input);
    }
}
#include "virtual_fullscreen.h"
static std::atomic<bool> menu_seen{false};
static bool virtual_wanted() { return ready.load() && owner_alive.load() && fresh_lease(state) && ((asked() & 8) || (whole.load() && (menu_seen.load() || (asked() & 4) || menu_flag() || background()))); }
// What the light mode needs: the three ways into user32 that carry a controller or a key.
static bool install_light() {
    HooksTurn turn;
    return user_hook("GetAsyncKeyState", fake_async_key, &real_async_key)
        && user_hook("GetRawInputData", quiet_raw_data, &raw_data)
        && user_hook("GetRawInputBuffer", quiet_raw_buffer, &raw_buffer)
        && MH_EnableHook(MH_ALL_HOOKS) == MH_OK;
}
static bool install_whole() {
    HooksTurn turn;
    return (real_async_key || install_light())
        && user_hook("GetForegroundWindow", fake_foreground, &real_foreground)
        && user_hook("GetActiveWindow", fake_active, &real_active)
        && user_hook("GetFocus", fake_focus, &real_focus)
        && user_hook("GetKeyState", fake_key, &real_key)
        && user_hook("GetKeyboardState", fake_keyboard, &real_keyboard)
        && user_hook("SetForegroundWindow", fake_set_foreground, &real_set_foreground)
        && user_hook("SetFocus", fake_set_focus, &real_set_focus)
        && user_hook("SetActiveWindow", fake_set_active, &real_set_active)
        && user_hook("SetCursorPos", fake_cursor, &real_cursor)
        && user_hook("ClipCursor", fake_clip, &real_clip)
        && user_hook("ShowWindow", fake_show, &real_show)
        && user_hook("DefWindowProcW", fake_def_w, &real_def_w)
        && user_hook("DefWindowProcA", fake_def_a, &real_def_a)
        && user_hook("RegisterRawInputDevices", fake_register_raw, &real_register_raw)
        && subclass(game_window()) && MH_EnableHook(MH_ALL_HOOKS) == MH_OK;
}
// Engines can capture the cursor before the compatibility DLL is attached. Adopt that capture
// only while this game is actually foreground and the clipping rectangle lies inside its own
// window.
static void adopt_clip() {
    RECT initial_clip{}, bounds{};
    if (own_window(real_foreground()) && GetClipCursor(&initial_clip) && GetWindowRect(game_window(), &bounds)
        && initial_clip.left >= bounds.left && initial_clip.top >= bounds.top
        && initial_clip.right <= bounds.right && initial_clip.bottom <= bounds.bottom) {
        AcquireSRWLockExclusive(&clip_lock);
        owned_clip = initial_clip; owns_clip = true;
        ReleaseSRWLockExclusive(&clip_lock);
    }
}
// NOTHING IS ASKED TWICE. Listing the process's modules takes the loader's lock and a few
// milliseconds of the game's own time, so the list is read again only after Windows says that
// something was loaded. Without that notice (it is not a documented promise), every two seconds.
static std::atomic<bool> modules_changed{true};
static void CALLBACK on_module(ULONG reason, const void*, void*) { if (reason == 1) modules_changed.store(true); }
static bool watch_modules() {
    using WatchFn = LONG (NTAPI*)(ULONG, void (CALLBACK*)(ULONG, const void*, void*), void*, void**);
    auto watch = reinterpret_cast<WatchFn>(GetProcAddress(GetModuleHandleW(L"ntdll.dll"), "LdrRegisterDllNotification"));
    static void* cookie = nullptr;
    // The callback lives here: this DLL must never leave.
    return watch && pin(reinterpret_cast<void*>(&on_module)) && watch(0, on_module, nullptr, &cookie) >= 0;
}
static DWORD WINAPI worker(void*) {
    auto pid = GetCurrentProcessId(); auto born = creation_time(GetCurrentProcess());
    wchar_t name[100]{}; mapping_name(name, pid, born);
    auto mapping = OpenFileMappingW(FILE_MAP_ALL_ACCESS, FALSE, name);
    if (!mapping) return 0;
    state = static_cast<VitrineBackground*>(MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, sizeof(VitrineBackground)));
    if (!valid_protocol(state, pid, born)) { if (state) UnmapViewOfFile(state); state = nullptr; CloseHandle(mapping); return 0; }
    // Recheck inside the process before installing any hooks.
    if (!clean_modules(pid) || MH_Initialize() != MH_OK) { InterlockedExchange(&state->status, -1); return 0; }
    whole.store(!(asked() & 2));
    if (!(whole.load() ? install_whole() : install_light())) {
        MH_Uninitialize(); InterlockedExchange(&state->status, -1); return 0;
    }
    arrived = GetTickCount64();
    ready.store(true);
    if (whole.load()) adopt_clip();
    HANDLE owner = nullptr; DWORD owner_pid = 0; uint64_t owner_born = 0;
    bool was_background = false;
    bool blocked = false;
    bool sunk = false;
    bool was_full = false;
    const bool watched = watch_modules();
    for (unsigned tick = 0;; ++tick) {
        if (owner_pid != state->owner_pid || owner_born != state->owner_created || !owner) {
            if (owner) CloseHandle(owner);
            owner_pid = state->owner_pid; owner_born = state->owner_created;
            owner = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, FALSE, owner_pid);
        }
        owner_alive.store(owner && creation_time(owner) == owner_born && WaitForSingleObject(owner, 0) == WAIT_TIMEOUT);
        if (!blocked && owner_alive.load() && (watched ? tick % 5 == 0 && modules_changed.exchange(false) : tick % 20 == 0) && !clean_modules(pid)) {
            blocked = true; ready.store(false);
        }
        // The dashboard needs the whole mode after all (exclusive fullscreen, second person).
        if (!whole.load() && !blocked && owner_alive.load() && fresh_lease(state) && !(asked() & 2)) {
            if (install_whole()) { whole.store(true); adopt_clip(); } else { InterlockedExchange(&state->status, -1); blocked = true; ready.store(false); }
        }
        // A game that has just opened is about to ask for fullscreen: this goes before all else.
        if (!blocked && owner_alive.load() && (asked() & 8)) swap_hooks();
        if (menu_flag()) { last_menu.store(GetTickCount64()); gi_skip.store(true); menu_seen.store(true); }
        // Before the first window the game is still loading its own libraries: only fullscreen is urgent.
        if (tick % 5 == 0 && (game_window() || !(asked() & 8))) { xinput_hooks(); if (!blocked) { dinput_hooks(); wgi_hooks(); gi_hooks();} }
        if (!sunk && !blocked && full_mode()) { sunk = true; sink_registered(); }
        auto window = game_window();
        if (blocked) InterlockedExchange(&state->status, -2);
        else if (whole.load() && !subclass(window)) { InterlockedExchange(&state->status, -1); owner_alive.store(false); }
        else InterlockedExchange(&state->status, 1);
        InterlockedExchange(&state->error, readers.load() | 0x100 | (whole.load() ? 0x200 : 0) | (really_exclusive.load() ? 0x400 : 0) | (asked_fullscreen.load() ? 0x800 : 0));
        // After the answer above: building the probe takes a moment, and the dashboard is waiting.
        if (tick % 5 == 0 && !blocked && whole.load()) swap_hooks();
        bool full = hands_off();
        if (full && !was_full) release_game_clip();
        was_full = full;
        bool now = background();
        if (now != was_background) {
            for (auto& hook : xinput) if (hook.installed) hook.original(now || hook.requested.load());
            if (now) {
                release_game_clip();
                PostMessageW(window, WM_ACTIVATEAPP, TRUE, 0);
                PostMessageW(window, WM_ACTIVATE, WA_ACTIVE, 0);
                PostMessageW(window, WM_SETFOCUS, 0, 0);
            } else if (window && !own_window(real_foreground())) {
                PostMessageW(window, WM_KILLFOCUS, reinterpret_cast<WPARAM>(real_foreground()), 0);
                PostMessageW(window, WM_ACTIVATE, WA_INACTIVE, reinterpret_cast<LPARAM>(real_foreground()));
                PostMessageW(window, WM_ACTIVATEAPP, FALSE, 0);
            }
            was_background = now;
        }
        // Somebody is waiting for the way out of the exclusive mode: the answer goes at once.
        // The rest of the time there is nobody to answer, and the game's process is left to sleep.
        if (!((asked() & 8) && !swap_done && GetTickCount64() - arrived < 60000) && !(state->error & 0x400)) { Sleep(100); continue; }
        for (int i = 0; i < 10; ++i) {
            Sleep(10);
            if ((asked() & 8) && !swap_done && GetModuleHandleW(L"dxgi.dll")) break;
            if (!(state->error & 0x400) || really_exclusive.load()) continue;
            InterlockedAnd(&state->error, ~0x400L); break;
        }
    }
}
BOOL WINAPI DllMain(HINSTANCE instance, DWORD reason, LPVOID) {
    if (reason == DLL_PROCESS_ATTACH) {
        // Never initialize hooks or wait while holding the loader lock.
        auto thread = CreateThread(nullptr, 0, worker, nullptr, 0, nullptr);
        if (thread) CloseHandle(thread);
    }
    return TRUE;
}
