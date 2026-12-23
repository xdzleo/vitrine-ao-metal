#include "policy.h"
#include <string>
#include <vector>
#include <cstdio>

struct Handle {
    HANDLE h{};
    ~Handle() { if (h && h != INVALID_HANDLE_VALUE) CloseHandle(h); }
};
struct View {
    VitrineBackground* data{};
    ~View() { if (data) UnmapViewOfFile(data); }
};
static int fail(const wchar_t* reason, int code) { fwprintf(stderr, L"%s\n", reason); return code; }

int wmain(int argc, wchar_t** argv) {
    // PID, creation FILETIME, canonical exe, window handle, installation root, and optionally
    // "menu": the dashboard's menu over a fullscreen game. That use is not limited to the
    // profile list (it does not keep the game playing without focus); every protection
    // check still applies.
    if (argc != 6 && argc != 7) return fail(L"Invalid background helper arguments", 2);
    bool menu_only = argc == 7;
    if (menu_only && wcscmp(argv[6], L"menu") != 0) return fail(L"Invalid background helper arguments", 2);
    wchar_t* end = nullptr;
    auto pid64 = _wcstoui64(argv[1], &end, 10);
    if (!pid64 || pid64 > MAXDWORD || *end) return 2;
    auto pid = static_cast<DWORD>(pid64);
    auto born = _wcstoui64(argv[2], &end, 10); if (!born || *end) return 2;
    auto window64 = _wcstoui64(argv[4], &end, 10); if (*end) return 2;
    // Window 0: a game that has just been started, before its first window (see bit 3 of `enabled`).
    if (!window64 && (!menu_only || wcscmp(argv[4], L"0") != 0)) return 2;
    auto window = reinterpret_cast<HWND>(static_cast<uintptr_t>(window64));
    if (pid == GetCurrentProcessId()) return 2;
    Handle query{OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, FALSE, pid)};
    if (!query.h || creation_time(query.h) != born || WaitForSingleObject(query.h, 0) != WAIT_TIMEOUT)
        return fail(L"Game identity changed", 3);
    wchar_t actual[32768]{}; DWORD chars = _countof(actual);
    if (!QueryFullProcessImageNameW(query.h, 0, actual, &chars) || _wcsicmp(actual, argv[3]) != 0)
        return fail(L"Game executable changed", 3);
    DWORD window_pid = 0; GetWindowThreadProcessId(window, &window_pid);
    if (window && (!IsWindow(window) || window_pid != pid)) return fail(L"Game window changed", 3);
    BOOL target_wow = FALSE, self_wow = FALSE;
    if (!IsWow64Process(query.h, &target_wow) || !IsWow64Process(GetCurrentProcess(), &self_wow) || target_wow != self_wow)
        return fail(L"Wrong helper architecture", 4);
    auto root = std::filesystem::path(argv[5]);
    auto exe = std::filesystem::path(actual);
    try {
        auto relative = std::filesystem::relative(exe, root);
        if (relative.empty() || *relative.begin() == L".."
            || protected_name(exe.wstring()) || !clean_installation(root))
            return fail(L"Background mode blocked by compatibility policy", 5);
        // A process being born has no module list to read yet.
        bool clean = clean_modules(pid);
        for (int i = 0; !clean && !window && i < 100; ++i) { Sleep(5); clean = clean_modules(pid); }
        if (!clean)
            return fail(L"Background mode blocked by compatibility policy", 5);
    } catch (...) { return 5; }
    wchar_t name[100]{}; mapping_name(name, pid, born);
    Handle mapping{OpenFileMappingW(FILE_MAP_ALL_ACCESS, FALSE, name)};
    View view{mapping.h ? static_cast<VitrineBackground*>(MapViewOfFile(mapping.h, FILE_MAP_ALL_ACCESS, 0, 0, sizeof(VitrineBackground))) : nullptr};
    auto state = view.data;
    if (!valid_protocol(state, pid, born) || !fresh_lease(state) || (window && state->window != window64) || state->owner_pid == pid)
        return fail(L"No dashboard lease", 6);
    Handle owner{OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, FALSE, state->owner_pid)};
    if (!owner.h || creation_time(owner.h) != state->owner_created || WaitForSingleObject(owner.h, 0) != WAIT_TIMEOUT)
        return fail(L"Dashboard identity changed", 6);

    wchar_t helper_path[32768]{};
    if (!GetModuleFileNameW(nullptr, helper_path, _countof(helper_path))) return 7;
    auto dll = std::filesystem::path(helper_path).parent_path() / L"vitrine_background.dll";
    if (!std::filesystem::is_regular_file(dll)) return fail(L"Background DLL missing", 7);
    if (InterlockedCompareExchange(&state->status, 0, 0) == 1) return 0;
    Handle process{OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_CREATE_THREAD
        | PROCESS_VM_OPERATION | PROCESS_VM_WRITE | PROCESS_VM_READ | SYNCHRONIZE, FALSE, pid)};
    if (!process.h || creation_time(process.h) != born) return fail(L"Game refused background mode", 8);
    // Resolve the remote kernel32 address by module RVA; never assume shared ASLR bases.
    auto kernel = GetModuleHandleW(L"kernel32.dll");
    auto loader = GetProcAddress(kernel, "LoadLibraryW");
    HMODULE containing{};
    if (!loader || !GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        reinterpret_cast<LPCWSTR>(loader), &containing)) return 8;
    wchar_t containing_path[MAX_PATH]{};
    GetModuleFileNameW(containing, containing_path, _countof(containing_path));
    auto containing_name = std::filesystem::path(containing_path).filename().wstring();
    uintptr_t remote_base = 0;
    // A process being born has not mapped it yet: it is waited for here, a few milliseconds, instead
    // of giving up (the next attempt came half a second later, after the game's fullscreen).
    for (int i = 0; !remote_base && i < (window ? 1 : 200); ++i) {
        if (i) { Sleep(5); if (WaitForSingleObject(process.h, 0) != WAIT_TIMEOUT) return 8; }
        Handle modules{CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid)};
        MODULEENTRY32W module{}; module.dwSize = sizeof(module);
        if (modules.h != INVALID_HANDLE_VALUE && Module32FirstW(modules.h, &module)) do {
            if (_wcsicmp(module.szModule, containing_name.c_str()) == 0) { remote_base = reinterpret_cast<uintptr_t>(module.modBaseAddr); break; }
        } while (Module32NextW(modules.h, &module));
    }
    if (!remote_base) return 8;
    auto remote_loader = reinterpret_cast<LPTHREAD_START_ROUTINE>(remote_base + reinterpret_cast<uintptr_t>(loader) - reinterpret_cast<uintptr_t>(containing));
    auto path = dll.wstring(); auto bytes = (path.size() + 1) * sizeof(wchar_t);
    auto remote = VirtualAllocEx(process.h, nullptr, bytes, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    if (!remote) return 8;
    SIZE_T written = 0;
    if (!WriteProcessMemory(process.h, remote, path.c_str(), bytes, &written) || written != bytes) {
        VirtualFreeEx(process.h, remote, 0, MEM_RELEASE); return 8;
    }
    Handle thread{CreateRemoteThread(process.h, nullptr, 0, remote_loader, remote, 0, nullptr)};
    if (!thread.h) { VirtualFreeEx(process.h, remote, 0, MEM_RELEASE); return 8; }
    if (WaitForSingleObject(thread.h, 5000) != WAIT_OBJECT_0)
        // The loader may still be reading it. Keep this allocation until process exit.
        return fail(L"Background loader timed out", 9);
    VirtualFreeEx(process.h, remote, 0, MEM_RELEASE);
    // LoadLibrary's pointer-sized return value is truncated by GetExitCodeThread on x64.
    // The DLL's explicit shared-memory handshake is the authority instead.
    for (int i = 0; i < 160; ++i) {
        auto status = InterlockedCompareExchange(&state->status, 0, 0);
        if (status == 1) return 0;
        if (status < 0 || WaitForSingleObject(process.h, 0) != WAIT_TIMEOUT) break;
        Sleep(50);
    }
    return fail(L"Background DLL did not acknowledge startup", 10);
}
