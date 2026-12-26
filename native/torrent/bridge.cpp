#include "bridge.h"
#include <libtorrent/session.hpp>
#include <libtorrent/magnet_uri.hpp>
#include <libtorrent/torrent_info.hpp>
#include <libtorrent/torrent_status.hpp>
#include <libtorrent/announce_entry.hpp>
#include <libtorrent/alert_types.hpp>
#include <libtorrent/load_torrent.hpp>
#include <libtorrent/read_resume_data.hpp>
#include <libtorrent/session_params.hpp>
#include <libtorrent/write_resume_data.hpp>
#include <chrono>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <iterator>
#include <memory>
#include <stdexcept>
#include <string>
#include <vector>

namespace lt = libtorrent;
struct ht_session { lt::session value; explicit ht_session(lt::settings_pack const& s) : value(s) {}
  explicit ht_session(lt::session_params p) : value(std::move(p)) {} };
struct ht_params { lt::add_torrent_params value; };
struct ht_handle { lt::torrent_handle value; };
static thread_local std::string last_error;
static char* copy_string(std::string const& s) {
  auto p = new char[s.size() + 1];
  std::memcpy(p, s.c_str(), s.size() + 1);
  return p;
}
template<class F> static int protect(F f) noexcept {
  try { f(); return 0; }
  catch (std::exception const& e) { try { last_error = e.what(); } catch (...) {} }
  catch (...) { try { last_error = "internal_error"; } catch (...) {} }
  return -1;
}
static std::shared_ptr<lt::torrent_info const> info(ht_handle* h) {
  auto result = h->value.torrent_file();
  if (!result) throw std::runtime_error("metadata_incomplete");
  return result;
}
static std::filesystem::path utf8(const char* p) { return std::filesystem::u8path(p); }
static std::vector<char> read_file(const char* path) {
  std::ifstream f(utf8(path), std::ios::binary);
  return {std::istreambuf_iterator<char>(f), std::istreambuf_iterator<char>()};
}
// Escreve ao lado e troca: quem ler no meio encontra o arquivo antigo inteiro.
static void write_file(const char* path, std::vector<char> const& b) {
  auto const target = utf8(path);
  auto part = target;
  part += ".novo";
  {
    std::ofstream f(part, std::ios::binary | std::ios::trunc);
    f.write(b.data(), std::streamsize(b.size()));
    f.close();
    if (!f) throw std::runtime_error("write_failed");
  }
  std::filesystem::rename(part, target);
}
// Os ajustes de velocidade, so os que a medicao aprovou (docs/DOWNLOADS-CLASSICOS.md).
static void fast(lt::settings_pack& s, uint16_t port) {
  // Porta zero e o autoteste: so dentro do PC, senao o Firewall do Windows abre um aviso.
  auto const n = std::to_string(port);
  s.set_str(lt::settings_pack::listen_interfaces, port ? "0.0.0.0:" + n + ",[::]:" + n : "127.0.0.1:0");
  // Todos os trackers de uma vez. De fabrica fala com um por vez, e so passa ao seguinte
  // quando o primeiro falha: um download comecava com meia duzia de pares.
  s.set_bool(lt::settings_pack::announce_to_all_trackers, true);
  s.set_bool(lt::settings_pack::announce_to_all_tiers, true);
  // Bater em mais portas por segundo. E o que enche a linha nos primeiros segundos.
  s.set_int(lt::settings_pack::connections_limit, 500);
  s.set_int(lt::settings_pack::connection_speed, 200);
  s.set_int(lt::settings_pack::torrent_connect_boost, 200);
  // De fabrica, basta um par por uTP para o TCP ser freado.
  s.set_int(lt::settings_pack::mixed_mode_algorithm, lt::settings_pack::prefer_tcp);
}
extern "C" {
char* ht_error() { try { return copy_string(last_error); } catch (...) { return nullptr; } }
void ht_string_free(char* p) { delete[] p; }
int ht_session_new(uint16_t port, ht_session** out) { return protect([&] {
  lt::settings_pack s;
  s.set_str(lt::settings_pack::listen_interfaces, "0.0.0.0:" + std::to_string(port));
  *out = new ht_session(s);
}); }
void ht_session_free(ht_session* p) { protect([&] { delete p; }); }
int ht_settings(ht_session* s, int32_t limit, const char* listen, const char* outgoing) { return protect([&] {
  lt::settings_pack settings;
  if (limit >= 0) settings.set_int(lt::settings_pack::download_rate_limit, limit);
  if (listen) settings.set_str(lt::settings_pack::listen_interfaces, listen);
  if (outgoing) settings.set_str(lt::settings_pack::outgoing_interfaces, outgoing);
  s->value.apply_settings(settings);
}); }
int ht_prepare(const char* magnet, const char* path, int seed, int selective, ht_params** out) { return protect([&] {
  auto p = std::make_unique<ht_params>();
  lt::error_code ec;
  p->value = lt::parse_magnet_uri(magnet, ec);
  if (ec) throw std::runtime_error("invalid_magnet");
  p->value.save_path = path;
  p->value.flags |= lt::torrent_flags::paused | lt::torrent_flags::auto_managed;
  if (seed) p->value.flags |= lt::torrent_flags::upload_mode;
  if (selective) p->value.flags |= lt::torrent_flags::default_dont_download;
  p->value.tracker_tiers.resize(p->value.trackers.size(), 0);
  *out = p.release();
}); }
void ht_params_free(ht_params* p) { protect([&] { delete p; }); }
int ht_tracker_count(ht_params* p, int32_t* n) { return protect([&] { *n = int32_t(p->value.trackers.size()); }); }
int ht_tracker_get(ht_params* p, int32_t i, char** url, int32_t* tier) { return protect([&] {
  *tier = p->value.tracker_tiers.at(i); *url = copy_string(p->value.trackers.at(i));
}); }
int ht_tracker_append(ht_params* p, const char* url, int32_t tier) { return protect([&] {
  p->value.trackers.emplace_back(url); p->value.tracker_tiers.push_back(tier);
}); }
int ht_add(ht_session* s, ht_params* p, ht_handle** out) { return protect([&] {
  auto h = std::make_unique<ht_handle>();
  h->value = s->value.add_torrent(p->value);
  *out = h.release();
}); }
void ht_handle_free(ht_handle* h) { protect([&] { delete h; }); }
int ht_equal(ht_handle* a, ht_handle* b, int32_t* equal) { return protect([&] { *equal = a->value == b->value; }); }
int ht_remove(ht_session* s, ht_handle* h, int part) { return protect([&] {
  if (h->value.is_valid()) {
    h->value.pause();
    s->value.remove_torrent(h->value, part ? lt::session::delete_partfile : lt::remove_flags_t{});
  }
}); }
int ht_pause(ht_handle* h) { return protect([&] {
  h->value.pause(); h->value.unset_flags(lt::torrent_flags::auto_managed);
}); }
int ht_resume(ht_handle* h) { return protect([&] {
  h->value.set_flags(lt::torrent_flags::auto_managed); h->value.resume();
}); }
int ht_download_mode(ht_handle* h, int selective) { return protect([&] {
  h->value.unset_flags(lt::torrent_flags::upload_mode);
  if (selective) h->value.set_flags(lt::torrent_flags::default_dont_download);
  else h->value.unset_flags(lt::torrent_flags::default_dont_download);
}); }
int ht_add_tracker(ht_handle* h, const char* url) { return protect([&] {
  for (auto const& tracker : h->value.trackers()) if (tracker.url == url) return;
  h->value.add_tracker(lt::announce_entry(url));
}); }
int ht_get_status(ht_handle* h, ht_status* out) { return protect([&] {
  auto s = h->value.status();
  *out = {s.total_wanted, s.total_wanted_done, s.all_time_download, s.progress,
    s.download_rate, s.upload_rate, s.num_peers, s.num_seeds, int32_t(s.state), int32_t(s.has_metadata)};
}); }
int ht_info(ht_handle* h, char** name, int64_t* size, int32_t* count) { return protect([&] {
  auto ti = info(h); *size = ti->total_size(); *count = ti->num_files(); *name = copy_string(ti->name());
}); }
int ht_file(ht_handle* h, int32_t i, char** path, int64_t* size) { return protect([&] {
  auto ti = info(h);
  if (i < 0 || i >= ti->num_files()) throw std::runtime_error("invalid_file_indices");
  auto index = lt::file_index_t(i); *size = ti->files().file_size(index);
  *path = copy_string(ti->files().file_path(index));
}); }
int ht_priorities(ht_handle* h, const uint8_t* p, int32_t count) { return protect([&] {
  std::vector<lt::download_priority_t> priorities;
  for (int32_t i = 0; i < count; ++i) priorities.emplace_back(p[i]);
  h->value.prioritize_files(priorities);
}); }
int ht_priorities_match(ht_handle* h, const uint8_t* p, int32_t count, int32_t* matches) { return protect([&] {
  auto priorities = h->value.get_file_priorities();
  *matches = int32_t(priorities.size()) == count;
  for (int32_t i = 0; *matches && i < count; ++i) *matches = priorities[i] == lt::download_priority_t(p[i]);
}); }
// ---- Acrescentado para o Matrix ----
int ht_session_open(uint16_t port, const char* state, ht_session** out) { return protect([&] {
  lt::session_params p;
  if (state) {
    // Os nos da DHT da ultima vez: sem eles, cada download recomeca a rede do zero.
    auto b = read_file(state);
    if (!b.empty()) try { p = lt::read_session_params(b, lt::session_handle::save_dht_state); } catch (...) { p = {}; }
  }
  fast(p.settings, port);
  *out = new ht_session(std::move(p));
}); }
int ht_session_save(ht_session* s, const char* state) { return protect([&] {
  write_file(state, lt::write_session_params_buf(s->value.session_state(lt::session_handle::save_dht_state),
    lt::session_handle::save_dht_state));
}); }
int ht_set(ht_session* s, const char* name, const char* value) { return protect([&] {
  int const i = lt::setting_by_name(name);
  if (i < 0) throw std::runtime_error("unknown_setting");
  lt::settings_pack p;
  switch (i & lt::settings_pack::type_mask) {
    case lt::settings_pack::string_type_base: p.set_str(i, value); break;
    case lt::settings_pack::int_type_base: p.set_int(i, std::stoi(value)); break;
    default: p.set_bool(i, std::string(value) == "1");
  }
  s->value.apply_settings(p);
}); }
int ht_prepare_file(const char* torrent, const char* path, ht_params** out) { return protect([&] {
  auto b = read_file(torrent);
  auto p = std::make_unique<ht_params>();
  p->value = lt::load_torrent_buffer(b);
  p->value.save_path = path;
  p->value.flags |= lt::torrent_flags::paused | lt::torrent_flags::auto_managed;
  p->value.tracker_tiers.resize(p->value.trackers.size(), 0);
  *out = p.release();
}); }
int ht_resume_load(ht_params** params, const char* resume, int32_t* used) { return protect([&] {
  *used = 0;
  auto b = read_file(resume);
  if (b.empty()) return;
  lt::error_code ec;
  auto r = lt::read_resume_data(b, ec);
  auto& now = (*params)->value;
  auto ours = now.ti ? now.ti->info_hashes() : now.info_hashes;
  auto theirs = r.ti ? r.ti->info_hashes() : r.info_hashes;
  bool const same = (ours.has_v1() && ours.v1 == theirs.v1) || (ours.has_v2() && ours.v2 == theirs.v2);
  if (ec || !r.ti || !same) return;
  // Do guardado valem as pecas, os metadados e os pares; o resto e do pedido de agora.
  r.save_path = now.save_path;
  r.flags = now.flags;
  r.trackers = now.trackers;
  r.tracker_tiers = now.tracker_tiers;
  if (r.url_seeds.empty()) r.url_seeds = now.url_seeds;
  now = std::move(r);
  *used = 1;
}); }
int ht_resume_save(ht_session* s, ht_handle* h, const char* resume, int32_t timeout_ms) { return protect([&] {
  auto const until = std::chrono::steady_clock::now() + std::chrono::milliseconds(timeout_ms);
  h->value.save_resume_data(lt::torrent_handle::save_info_dict | lt::torrent_handle::flush_disk_cache);
  for (;;) {
    auto left = std::chrono::duration_cast<lt::time_duration>(until - std::chrono::steady_clock::now());
    if (left.count() <= 0 || !s->value.wait_for_alert(left)) throw std::runtime_error("resume_timeout");
    std::vector<lt::alert*> alerts;
    s->value.pop_alerts(&alerts);
    for (auto* a : alerts) {
      if (lt::alert_cast<lt::save_resume_data_failed_alert>(a)) throw std::runtime_error("resume_failed");
      if (auto* r = lt::alert_cast<lt::save_resume_data_alert>(a)) {
        if (!r->params.ti) throw std::runtime_error("metadata_incomplete");
        write_file(resume, lt::write_resume_data_buf(r->params));
        return;
      }
    }
  }
}); }
int ht_private(ht_params* p, int32_t* out) { return protect([&] { *out = p->value.ti && p->value.ti->priv(); }); }
}
