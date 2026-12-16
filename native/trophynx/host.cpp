// trophynx_host: runs TrophyNX's rule engine on the save folder of a Switch emulator.
// Copyright (C) the Tungsten and TrophyNX authors. GPL-2.0-or-later, like the engine (see LICENSE).
//
//   trophynx_host.exe <definition.json> [<save folder> [<keys folder>]]
//
// Reads only. Prints one JSON object: the save's status and every achievement with its progress.
// Without a save folder, the list alone. A separate program on purpose: it parses files written by
// games, and a bad one must not take the dashboard down with it.
#include "cJSON.h"
#include "rules.h"
#include <clocale>
#include <cstdio>

namespace {
class FolderSave : public SaveSource {
public:
    explicit FolderSave(std::string root) : m_root(std::move(root)) {}
    bool open(uint64_t) override { return pathExists(m_root); }
    void close() override {}
    std::string lastError() override { return "no save data"; }
    bool readAll(const std::string& rel, std::vector<uint8_t>& out) override {
        // The names come from a downloaded list: never outside the save.
        if (rel.find("..") != std::string::npos || rel.find(':') != std::string::npos || rel.empty() || rel[0] == '/' || rel[0] == '\\') return false;
        return readFile(m_root + "/" + rel, out);
    }
    void listSaveFiles(std::vector<std::pair<std::string, uint64_t>>& out) override {
        out.clear();
        listFilesRecursive(m_root + "/", "", out);
    }
private:
    std::string m_root;
};

const char* kind(RuleType t) {
    if (isSaveRule(t)) return "save";
    if (t == RuleType::PlaytimeHours) return "hours";
    if (t == RuleType::Launches) return "launches";
    return "other";
}

std::string utf8(const wchar_t* w) {
    std::string s;
    for (; *w; w++) {
        uint32_t c = *w;
        if (c >= 0xD800 && c < 0xDC00 && w[1]) c = 0x10000 + ((c - 0xD800) << 10) + (*++w - 0xDC00);
        if (c < 0x80) s += (char)c;
        else if (c < 0x800) { s += (char)(0xC0 | c >> 6); s += (char)(0x80 | (c & 63)); }
        else if (c < 0x10000) { s += (char)(0xE0 | c >> 12); s += (char)(0x80 | (c >> 6 & 63)); s += (char)(0x80 | (c & 63)); }
        else { s += (char)(0xF0 | c >> 18); s += (char)(0x80 | (c >> 12 & 63)); s += (char)(0x80 | (c >> 6 & 63)); s += (char)(0x80 | (c & 63)); }
    }
    return s;
}
}  // namespace

int wmain(int argc, wchar_t** argv) {
    setlocale(LC_CTYPE, ".UTF8");   // fopen and stat take UTF-8 paths
    if (argc < 2) return 2;
    std::vector<uint8_t> text;
    if (!readFile(utf8(argv[1]), text)) return 3;
    GameDef def;
    std::string err;
    if (!parseGameDef(std::string(text.begin(), text.end()).c_str(), def, err)) return 4;
    if (!def.sdSaveDir.empty()) return 5;   // a homebrew port's folder of the SD card, not this save
    if (argc > 3) setSaveKeyDir(utf8(argv[3]));
    Game g;
    g.id = def.id;
    applyGameDef(g, def);
    if (argc > 2) {
        FolderSave src(utf8(argv[2]));
        evaluateSave(g, src);
    }
    static const char* const STATUS[] = {"none", "ok", "no_save", "unreadable", "needs_key"};
    cJSON* root = cJSON_CreateObject();
    cJSON_AddStringToObject(root, "name", def.name.c_str());
    cJSON_AddStringToObject(root, "status", STATUS[(int)g.saveStatus]);
    cJSON* list = cJSON_AddArrayToObject(root, "achievements");
    for (const Achievement& a : g.achs) {
        if (a.rule.type == RuleType::Memory) continue;   // only the console's live module can read these
        cJSON* o = cJSON_CreateObject();
        cJSON_AddStringToObject(o, "id", a.id.c_str());
        cJSON_AddStringToObject(o, "name", a.name.c_str());
        cJSON_AddStringToObject(o, "desc", a.desc.c_str());
        cJSON_AddNumberToObject(o, "points", a.points);
        cJSON_AddStringToObject(o, "tier", a.tier.c_str());
        cJSON_AddBoolToObject(o, "hidden", a.hidden);
        cJSON_AddStringToObject(o, "kind", kind(a.rule.type));
        cJSON_AddNumberToObject(o, "target", a.rule.target);
        cJSON_AddNumberToObject(o, "value", a.value);
        cJSON_AddBoolToObject(o, "met", isSaveRule(a.rule.type) && g.saveStatus == SaveStatus::Ok && a.value + 1e-9 >= a.rule.target);
        cJSON_AddItemToArray(list, o);
    }
    char* out = cJSON_PrintUnformatted(root);
    if (!out) return 6;
    fputs(out, stdout);
    return fflush(stdout) ? 7 : 0;
}
