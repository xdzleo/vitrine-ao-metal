// Test double, never distributed. No hardware or system XInput state is touched.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
static volatile LONG requested = 1;
extern "C" __declspec(dllexport) void WINAPI XInputEnable(BOOL enabled) { InterlockedExchange(&requested, enabled != FALSE); }
extern "C" __declspec(dllexport) int WINAPI FixtureEnabled() { return InterlockedCompareExchange(&requested, 0, 0); }
#if defined(_M_IX86)
#pragma comment(linker, "/EXPORT:XInputEnable=_XInputEnable@4")
#pragma comment(linker, "/EXPORT:FixtureEnabled=_FixtureEnabled@0")
#endif
