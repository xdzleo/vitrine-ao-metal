#pragma once
#include "protocol.h"
#include "policy.generated.h"
#include <algorithm>
#include <filesystem>
#include <string>
#include <tlhelp32.h>

inline bool protected_name(std::wstring text) {
    std::transform(text.begin(), text.end(), text.begin(), towlower);
    for (auto marker : PROTECTED_MARKERS) if (text.find(marker) != std::wstring::npos) return true;
    return false;
}
inline bool allowed_exe(const std::filesystem::path& path) {
    auto name = path.filename().wstring();
    for (auto profile : BACKGROUND_PROFILES) if (_wcsicmp(name.c_str(), profile) == 0) return true;
    return false;
}
// Fail closed on incomplete scans, reparse points, excessive depth and I/O errors.
inline bool clean_installation(const std::filesystem::path& root) {
    try {
        if (!root.is_absolute() || root == root.root_path() || protected_name(root.wstring())) return false;
        if (GetFileAttributesW(root.c_str()) & FILE_ATTRIBUTE_REPARSE_POINT) return false;
        size_t count = 0;
        for (auto it = std::filesystem::recursive_directory_iterator(root);
             it != std::filesystem::recursive_directory_iterator(); ++it) {
            if (++count > 30000 || it.depth() > 10) return false;
            if (protected_name(it->path().filename().wstring())) return false;
            auto attributes = GetFileAttributesW(it->path().c_str());
            if (attributes == INVALID_FILE_ATTRIBUTES || (attributes & FILE_ATTRIBUTE_REPARSE_POINT)) return false;
        }
        return true;
    } catch (...) { return false; }
}
inline bool clean_modules(DWORD pid) {
    HANDLE snapshot = INVALID_HANDLE_VALUE;
    for (int retry = 0; retry < 4; ++retry) {
        snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid);
        if (snapshot != INVALID_HANDLE_VALUE || GetLastError() != ERROR_BAD_LENGTH) break;
    }
    if (snapshot == INVALID_HANDLE_VALUE) return false;
    MODULEENTRY32W module{}; module.dwSize = sizeof(module);
    bool clean = Module32FirstW(snapshot, &module) != FALSE;
    if (clean) {
        do { if (protected_name(module.szExePath)) { clean = false; break; } }
        while (Module32NextW(snapshot, &module));
        if (clean && GetLastError() != ERROR_NO_MORE_FILES) clean = false;
    }
    CloseHandle(snapshot);
    return clean;
}
