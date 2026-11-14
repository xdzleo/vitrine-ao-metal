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
    // `error`: written by the DLL, how many XInput readers it hooked (0: it cannot keep the
    // controller away from the game). `menu`: written by the dashboard, nonzero while its
    // own window is open over the game; the game then keeps believing it is focused and
    // reads a neutral controller. Same 64 bytes as before: `menu` was `reserved`.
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
