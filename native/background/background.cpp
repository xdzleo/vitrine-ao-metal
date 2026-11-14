#include "policy.h"
#include "MinHook.h"
#include <atomic>

static VitrineBackground* state = nullptr;
static std::atomic<bool> ready{false}, owner_alive{false};
static decltype(&GetForegroundWindow) real_foreground = nullptr;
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
static bool configured() {
    return ready.load() && owner_alive.load() && state
        && InterlockedCompareExchange(&state->enabled, 0, 0) && fresh_lease(state);
}
// All spoofing is local to this game. The actual Windows foreground is never changed.
static bool two_screens() {
    if (!configured()) return false;
    HWND window = game_window(), foreground = real_foreground();
    DWORD pid = 0;
    if (!window || !IsWindow(window) || IsIconic(window) || !foreground) return false;
    GetWindowThreadProcessId(foreground, &pid);
    return pid != GetCurrentProcessId()
        && MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST)
            != MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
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
    if (!menu_flag()) return false;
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
static SHORT WINAPI fake_async_key(int key) { return background() ? 0 : real_async_key(key); }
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
static BOOL WINAPI fake_cursor(int x, int y) { return background() ? TRUE : real_cursor(x, y); }
static BOOL WINAPI fake_clip(const RECT* rect) {
    if (background() && rect) return TRUE;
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
struct StateHook { XInputStateFn original{}; bool installed = false; };
static StateHook xstate[5][2];
template<int I, int J> static DWORD WINAPI quiet_state(DWORD user, void* out) {
    auto result = xstate[I][J].original(user, out);
    // XINPUT_STATE: packet number (4 bytes), then the 12-byte XINPUT_GAMEPAD.
    if (result == ERROR_SUCCESS && out && menu_flag()) ZeroMemory(static_cast<BYTE*>(out) + 4, 12);
    return result;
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
        // XInputGetState by name; ordinal 100 is the undocumented XInputGetStateEx (1.3 and 1.4).
        const char* exports[2] = {"XInputGetState", MAKEINTRESOURCEA(100)};
        for (int j = 0; j < 2; ++j) {
            if (xstate[i][j].installed) { ++installed; continue; }
            auto address = GetProcAddress(module, exports[j]);
            if (!address) continue;
            HMODULE pinned{};
            if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
                reinterpret_cast<LPCWSTR>(address), &pinned)) continue;
            if (MH_CreateHook(reinterpret_cast<void*>(address), reinterpret_cast<void*>(quiet_states[i][j]),
                reinterpret_cast<void**>(&xstate[i][j].original)) == MH_OK) {
                if (MH_EnableHook(reinterpret_cast<void*>(address)) == MH_OK) { xstate[i][j].installed = true; ++installed; }
                else MH_RemoveHook(reinterpret_cast<void*>(address));
            }
        }
    }
    return installed;
}
static void xinput_hooks() {
    const wchar_t* names[] = {L"xinput1_4.dll", L"xinput1_3.dll", L"xinput9_1_0.dll", L"xinput1_2.dll", L"xinput1_1.dll"};
    if (state) InterlockedExchange(&state->error, state_hooks(names));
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
        if (MH_CreateHook(reinterpret_cast<void*>(address), reinterpret_cast<void*>(replacements[i]),
            reinterpret_cast<void**>(&xinput[i].original)) == MH_OK) {
            if (MH_EnableHook(reinterpret_cast<void*>(address)) == MH_OK) xinput[i].installed = true;
            else MH_RemoveHook(reinterpret_cast<void*>(address));
        }
    }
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
    bool ok = user_hook("GetForegroundWindow", fake_foreground, &real_foreground)
        && user_hook("GetActiveWindow", fake_active, &real_active)
        && user_hook("GetFocus", fake_focus, &real_focus)
        && user_hook("GetAsyncKeyState", fake_async_key, &real_async_key)
        && user_hook("GetKeyState", fake_key, &real_key)
        && user_hook("GetKeyboardState", fake_keyboard, &real_keyboard)
        && user_hook("SetForegroundWindow", fake_set_foreground, &real_set_foreground)
        && user_hook("SetFocus", fake_set_focus, &real_set_focus)
        && user_hook("SetActiveWindow", fake_set_active, &real_set_active)
        && user_hook("SetCursorPos", fake_cursor, &real_cursor)
        && user_hook("ClipCursor", fake_clip, &real_clip)
        && user_hook("ShowWindow", fake_show, &real_show)
        && user_hook("DefWindowProcW", fake_def_w, &real_def_w)
        && user_hook("DefWindowProcA", fake_def_a, &real_def_a);
    if (!ok || !subclass(game_window()) || MH_EnableHook(MH_ALL_HOOKS) != MH_OK) {
        MH_Uninitialize(); InterlockedExchange(&state->status, -1); return 0;
    }
    ready.store(true);
    // Engines can capture the cursor before the compatibility DLL is attached.
    // Adopt that capture only while this game is actually foreground and the
    // clipping rectangle lies inside its own window.
    RECT initial_clip{}, bounds{};
    if (own_window(real_foreground()) && GetClipCursor(&initial_clip) && GetWindowRect(game_window(), &bounds)
        && initial_clip.left >= bounds.left && initial_clip.top >= bounds.top
        && initial_clip.right <= bounds.right && initial_clip.bottom <= bounds.bottom) {
        AcquireSRWLockExclusive(&clip_lock);
        owned_clip = initial_clip; owns_clip = true;
        ReleaseSRWLockExclusive(&clip_lock);
    }
    HANDLE owner = nullptr; DWORD owner_pid = 0; uint64_t owner_born = 0;
    bool was_background = false;
    bool blocked = false;
    for (unsigned tick = 0;; ++tick) {
        if (owner_pid != state->owner_pid || owner_born != state->owner_created || !owner) {
            if (owner) CloseHandle(owner);
            owner_pid = state->owner_pid; owner_born = state->owner_created;
            owner = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, FALSE, owner_pid);
        }
        owner_alive.store(owner && creation_time(owner) == owner_born && WaitForSingleObject(owner, 0) == WAIT_TIMEOUT);
        if (!blocked && tick % 20 == 0 && owner_alive.load() && !clean_modules(pid)) {
            blocked = true; ready.store(false);
        }
        if (tick % 5 == 0) xinput_hooks();
        auto window = game_window();
        if (blocked) InterlockedExchange(&state->status, -2);
        else if (!subclass(window)) { InterlockedExchange(&state->status, -1); owner_alive.store(false); }
        else InterlockedExchange(&state->status, 1);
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
        Sleep(100);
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
