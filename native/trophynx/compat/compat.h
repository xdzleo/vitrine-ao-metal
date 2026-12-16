// Pulled in before every upstream file (cl /FI): the few POSIX and GCC names they use. Upstream stays untouched.
#pragma once
#ifdef __cplusplus
#include <direct.h>
#include <intrin.h>
#include <sys/stat.h>
inline int mkdir(const char* path, int) { return _mkdir(path); }
#define __builtin_popcount __popcnt
#ifndef S_ISDIR
#define S_ISDIR(m) (((m) & _S_IFMT) == _S_IFDIR)
#endif
#endif
