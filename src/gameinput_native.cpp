// The official SDK supplies COM layouts and its version-aware static loader.
#include <windows.h>
#include <atomic>
#include <mutex>
#include <new>
#include <vector>
#include <array>
#include <cstring>
#include "GameInput.h"
using namespace GameInput::v3;

struct BridgeInput {
    IGameInput* api{};
    IGameInputReading* last{};
    /* O CONTROLE EM USO, com algo apertado. Com dois ligados, a leitura do outro, parado,
     * dizia "nada apertado" no meio de um arrasto: o clique soltava e apertava sozinho. */
    IGameInputDevice* active{};
    bool busy{};
    HANDLE wake{};
    GameInputCallbackToken reading{}, system{};
    std::atomic<unsigned> guide{0};
    // O botão central apertado agora (para o segurado: a troca de aplicativo).
    std::atomic<unsigned> guide_down{0};
};
struct VgiState {
    uint64_t timestamp;
    uint32_t buttons;
    float left_trigger, right_trigger, x, y;
    uint32_t sony;
    // O analógico direito: o mouse do controle rola a tela com ele.
    float rx, ry;
};
/* CONTROLES POR TELA. Os controles mandados para outra tela (Configurações > Controle e
 * aparelhos) não comandam a Vitrine: a leitura os pula, e o Guia deles não abre o menu.
 * A lista é do processo, trocada pela interface a qualquer momento. */
static std::mutex g_blocked_mutex;
static std::vector<std::array<uint8_t,32>> g_blocked;
static bool blocked(IGameInputDevice* device) {
    if(!device)return false;
    const GameInputDeviceInfo* info=nullptr;device->GetDeviceInfo(&info);
    if(!info)return false;
    std::lock_guard<std::mutex> lock(g_blocked_mutex);
    for(auto& id:g_blocked) if(std::memcmp(id.data(),info->deviceId.value,32)==0) return true;
    return false;
}
extern "C" void vgi_block(const uint8_t* ids,uint32_t count) {
    std::lock_guard<std::mutex> lock(g_blocked_mutex);
    g_blocked.clear();
    for(uint32_t i=0;i<count;i++){std::array<uint8_t,32> id;std::memcpy(id.data(),ids+i*32,32);g_blocked.push_back(id);}
}
static void CALLBACK reading_changed(GameInputCallbackToken,void* context,IGameInputReading*) {
    SetEvent(static_cast<BridgeInput*>(context)->wake);
}
static void CALLBACK system_changed(GameInputCallbackToken,void* context,IGameInputDevice* device,uint64_t,
                                   GameInputSystemButtons now,GameInputSystemButtons before) {
    auto* c=static_cast<BridgeInput*>(context);
    if(blocked(device))return;
    if ((now & GameInputSystemButtonGuide) && !(before & GameInputSystemButtonGuide)) c->guide.fetch_add(1,std::memory_order_release);
    c->guide_down.store((now & GameInputSystemButtonGuide)?1u:0u,std::memory_order_release);
    SetEvent(c->wake);
}
extern "C" void vgi_close(BridgeInput* c) {
    if (!c) return;
    if (c->api) {
        // Unregister waits for running callbacks before freeing their context.
        if(c->reading)c->api->UnregisterCallback(c->reading);
        if(c->system)c->api->UnregisterCallback(c->system);
        if(c->last)c->last->Release();
        if(c->active)c->active->Release();
        c->api->Release();
    }
    if(c->wake)CloseHandle(c->wake);
    delete c;
}
// GameInput is a per-process singleton. Keep the factory reference for the
// process lifetime, as required by the SDK's lifecycle guidance. Recovery can
// close/reopen its reader while a previous input thread is still unwinding;
// never race singleton teardown against that new reader's GetCurrentReading.
static IGameInput* retained_api() {
    static IGameInput* process_api=[]() {
        IGameInput* api=nullptr;
        if(FAILED(GameInputCreate(&api)))return static_cast<IGameInput*>(nullptr);
        return api;
    }();
    if(process_api)process_api->AddRef();
    return process_api;
}
extern "C" BridgeInput* vgi_open() {
    auto* c=new(std::nothrow) BridgeInput;
    if(!c)return nullptr;
    c->wake=CreateEventW(nullptr,FALSE,FALSE,nullptr);
    if(!c->wake){vgi_close(c);return nullptr;}
    c->api=retained_api();
    if(!c->api){vgi_close(c);return nullptr;}
    c->api->SetFocusPolicy(GameInputEnableBackgroundInput | GameInputEnableBackgroundGuideButton);
    if(FAILED(c->api->RegisterReadingCallback(nullptr,GameInputKindGamepad,c,reading_changed,&c->reading))){vgi_close(c);return nullptr;}
    c->api->RegisterSystemButtonCallback(nullptr,GameInputSystemButtonGuide,c,system_changed,&c->system);
    return c;
}
extern "C" void vgi_wait(BridgeInput* c,uint32_t ms){WaitForSingleObject(c->wake,ms);}
extern "C" uint32_t vgi_guide(BridgeInput* c){return c->guide.exchange(0,std::memory_order_acquire);}
extern "C" uint32_t vgi_guide_down(BridgeInput* c){return c->guide_down.load(std::memory_order_acquire);}
extern "C" uint64_t vgi_now(BridgeInput* c){return c->api->GetCurrentTimestamp();}
/* Os controles ligados, para a lista das Configurações. */
struct VgiDevice { uint8_t id[32]; uint16_t vendor, product; char name[128]; };
struct DeviceList { std::vector<VgiDevice> items; };
static void CALLBACK device_found(GameInputCallbackToken,void* context,IGameInputDevice* device,uint64_t,
                                  GameInputDeviceStatus now,GameInputDeviceStatus) {
    if(!(now & GameInputDeviceConnected)||!device)return;
    const GameInputDeviceInfo* info=nullptr;device->GetDeviceInfo(&info);
    if(!info)return;
    VgiDevice d{};std::memcpy(d.id,info->deviceId.value,32);d.vendor=info->vendorId;d.product=info->productId;
    if(info->displayName)strncpy_s(d.name,info->displayName,_TRUNCATE);
    static_cast<DeviceList*>(context)->items.push_back(d);
}
static int vgi_read_one(BridgeInput* c,VgiState* out);
extern "C" uint32_t vgi_devices(VgiDevice* out,uint32_t max) {
    IGameInput* api=retained_api();
    if(!api)return 0;
    DeviceList list;GameInputCallbackToken token{};
    if(SUCCEEDED(api->RegisterDeviceCallback(nullptr,GameInputKindGamepad,GameInputDeviceConnected,GameInputBlockingEnumeration,&list,device_found,&token))){
        api->UnregisterCallback(token);
    }
    api->Release();
    uint32_t n=0;
    for(auto& d:list.items){if(n>=max)break;out[n++]=d;}
    return n;
}
extern "C" int vgi_read(BridgeInput* c,VgiState* out) {
    // Leituras de controles de outra tela são puladas aqui mesmo, sem virar evento.
    for(int skipped=0;skipped<256;skipped++){
    int r=vgi_read_one(c,out);
    if(r!=2)return r;
    }
    return 0;
}
static bool resting(const GameInputGamepadState& s) {
    auto centered=[](float x,float y){return x*x+y*y<0.09f;};
    return s.buttons==GameInputGamepadNone && s.leftTrigger<0.2f && s.rightTrigger<0.2f
        && centered(s.leftThumbstickX,s.leftThumbstickY) && centered(s.rightThumbstickX,s.rightThumbstickY);
}
static int vgi_read_one(BridgeInput* c,VgiState* out) {
    // Desligou com algo apertado: recomeça, mesmo que a última leitura seja do outro.
    if(c->busy && !(c->active->GetDeviceStatus() & GameInputDeviceConnected))return -1;
    if(c->last) {
        IGameInputDevice* previous=nullptr;c->last->GetDevice(&previous);
        bool connected=previous && (previous->GetDeviceStatus() & GameInputDeviceConnected);
        if(previous)previous->Release();
        if(!connected)return -1;
    }
    IGameInputReading* reading=nullptr;
    HRESULT hr=c->last ? c->api->GetNextReading(c->last,GameInputKindGamepad,nullptr,&reading)
                       : c->api->GetCurrentReading(GameInputKindGamepad,nullptr,&reading);
    if(hr==GAMEINPUT_E_READING_NOT_FOUND)return 0;
    if(FAILED(hr)) {
        hr=c->api->GetCurrentReading(GameInputKindGamepad,nullptr,&reading);
        if(FAILED(hr))return -1;
        if(c->last && c->last->GetTimestamp()==reading->GetTimestamp()) {reading->Release();return 0;}
    }
    IGameInputDevice* device=nullptr;reading->GetDevice(&device);
    if(!device){reading->Release();return -1;}
    if(!(device->GetDeviceStatus() & GameInputDeviceConnected)){device->Release();reading->Release();return -1;}
    if(blocked(device)){device->Release();if(c->last)c->last->Release();c->last=reading;return 2;}
    GameInputGamepadState state{};
    if(!reading->GetGamepadState(&state)){device->Release();reading->Release();return -1;}
    bool still=resting(state);
    if(c->busy && still && device!=c->active){device->Release();if(c->last)c->last->Release();c->last=reading;return 2;}
    if(device!=c->active){if(c->active)c->active->Release();c->active=device;device->AddRef();}
    c->busy=!still;
    const GameInputDeviceInfo* info=nullptr;device->GetDeviceInfo(&info);
    *out={reading->GetTimestamp(),static_cast<uint32_t>(state.buttons),state.leftTrigger,state.rightTrigger,
          state.leftThumbstickX,-state.leftThumbstickY,info && info->vendorId==0x054c ? 1u:0u,
          state.rightThumbstickX,-state.rightThumbstickY};
    device->Release();if(c->last)c->last->Release();c->last=reading;
    return 1;
}
