// The four directory calls fileutil.cpp uses. Paths are UTF-8.
#pragma once
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <string>
struct dirent { char d_name[1024]; };
struct DIR { HANDLE h; WIN32_FIND_DATAW data; bool first; dirent entry; };
inline DIR* opendir(const char* path) {
    std::wstring w((size_t)MultiByteToWideChar(CP_UTF8, 0, path, -1, nullptr, 0), L'\0');
    if (w.empty()) return nullptr;
    MultiByteToWideChar(CP_UTF8, 0, path, -1, &w[0], (int)w.size());
    w.pop_back();
    w += L"\\*";
    DIR* d = new DIR();
    d->h = FindFirstFileW(w.c_str(), &d->data);
    d->first = true;
    if (d->h == INVALID_HANDLE_VALUE) { delete d; return nullptr; }
    return d;
}
inline dirent* readdir(DIR* d) {
    if (!d->first && !FindNextFileW(d->h, &d->data)) return nullptr;
    d->first = false;
    // Links are never followed: a save is plain files and folders.
    while (d->data.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT)
        if (!FindNextFileW(d->h, &d->data)) return nullptr;
    if (!WideCharToMultiByte(CP_UTF8, 0, d->data.cFileName, -1, d->entry.d_name, sizeof d->entry.d_name, nullptr, nullptr)) d->entry.d_name[0] = '.', d->entry.d_name[1] = 0;
    return &d->entry;
}
inline int closedir(DIR* d) { FindClose(d->h); delete d; return 0; }
