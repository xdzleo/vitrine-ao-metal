#pragma once
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <cstdint>
#include <cwchar>

// Same 64-byte ABI in the 32-bit helper, 64-bit dashboard and both DLLs.
struct alignas(8) VitrineBackground {
    uint32_t magic, version, game_pid, owner_pid;
    uint64_t game_created, owner_created, window;
    volatile LONG64 heartbeat;
    // `enabled`: written by the dashboard. Bit 0, the game plays without the focus; bit 1,
    // LIGHT: hook only the controller readers, never the window or the focus; bit 2, leave the
    // real exclusive fullscreen now, before any menu: the way out changes the monitor's mode;
    // bit 3 (8), the game has just opened: its requests for fullscreen are answered with a
    // borderless window from the start, so the monitor never changes mode at all.
    // `error`: written by the DLL. Low byte, how many XInput readers it hooked (0: it cannot
    // keep the controller away from an exclusive fullscreen game); 0x100, this DLL knows the
    // light mode and `menu` == 2; 0x200, the full mode is installed; 0x400, the
    // game is in the real exclusive fullscreen and must leave it before being covered; 0x800,
    // the game asked for fullscreen (real or answered here): the full mode is needed.
    // `menu`: written by the dashboard while its window is over the game. 1: the game keeps
    // believing it is focused and reads a neutral controller; 2: only the controller. Bit 2 (4)
    // on top of either: stay in the real exclusive fullscreen for now, the dashboard is still
    // putting a picture of the game under its window.
    volatile LONG enabled, status, error, menu;
};
static_assert(sizeof(VitrineBackground) == 64, "background protocol ABI");
constexpr uint32_t BACKGROUND_MAGIC = 0x56424731;
constexpr uint32_t BACKGROUND_VERSION = 1;
constexpr ULONGLONG BACKGROUND_LEASE_MS = 2500;

inline uint64_t creation_time(HANDLE process) {
    FILETIME c{}, e{}, k{}, u{};
    if (!GetProcessTimes(process, &c, &e, &k, &u)) return 0;
    return (uint64_t(c.dwHighDateTime) << 32) | c.dwLowDateTime;
}
inline void mapping_name(wchar_t (&name)[100], DWORD pid, uint64_t born) {
    swprintf_s(name, L"Local\\Vitrine.Background.%lu.%llu", pid, static_cast<unsigned long long>(born));
}
inline bool valid_protocol(const VitrineBackground* state, DWORD pid, uint64_t born) {
    return state && state->magic == BACKGROUND_MAGIC && state->version == BACKGROUND_VERSION
        && state->game_pid == pid && state->game_created == born;
}
inline bool fresh_lease(VitrineBackground* state) {
    auto tick = static_cast<ULONGLONG>(InterlockedCompareExchange64(&state->heartbeat, 0, 0));
    auto now = GetTickCount64();
    return tick != 0 && tick <= now && now - tick < BACKGROUND_LEASE_MS;
}
