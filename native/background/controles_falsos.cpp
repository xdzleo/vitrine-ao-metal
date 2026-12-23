// Só do teste (`scripts/controle-no-menu-smoke.py`), nunca do produto: XInput, DirectInput e
// GameInput de mentira, numa DLL só, copiada com o nome de cada uma para a pasta do jogo falso.
// O controle fica apertado enquanto o evento `Local\Vitrine.Teste.Apertado` está ligado. As
// interfaces são as do SDK, então a posição de cada método é a mesma das DLLs de verdade.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#define DIRECTINPUT_VERSION 0x0800
#include <windows.h>
#include <xinput.h>
#include <dinput.h>
#include <GameInput.h>
#include <algorithm>
#include <atomic>
#include <mutex>
#include <vector>
static bool apertado() {
    static HANDLE e = CreateEventW(nullptr, TRUE, FALSE, L"Local\\Vitrine.Teste.Apertado");
    return WaitForSingleObject(e, 0) == WAIT_OBJECT_0;
}
/* XInput */
extern "C" DWORD WINAPI FalsoEstado(DWORD vaga, XINPUT_STATE* s) {
    if (vaga) return ERROR_DEVICE_NOT_CONNECTED;
    static DWORD pacote = 0; *s = {}; s->dwPacketNumber = ++pacote;
    if (apertado()) s->Gamepad = {XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_DPAD_DOWN, 255, 255, 30000, 30000, 0, 0};
    return ERROR_SUCCESS;
}
extern "C" DWORD WINAPI FalsoEstadoEx(DWORD vaga, XINPUT_STATE* s) { auto r = FalsoEstado(vaga, s); if (!r) s->Gamepad.sThumbRX = 1; return r; }
extern "C" DWORD WINAPI FalsaTecla(DWORD, DWORD, XINPUT_KEYSTROKE* k) {
    static bool antes = false; bool agora = apertado();
    if (agora == antes) return ERROR_EMPTY;
    antes = agora; *k = {}; k->VirtualKey = VK_PAD_A; k->Flags = agora ? XINPUT_KEYSTROKE_KEYDOWN : XINPUT_KEYSTROKE_KEYUP; return ERROR_SUCCESS;
}
/* DirectInput */
struct Aparelho : IDirectInputDevice8W {
    std::atomic<ULONG> refs{1}; bool teclado, antes = false; std::vector<DIDEVICEOBJECTDATA> fila;
    explicit Aparelho(bool t) : teclado(t) {}
    STDMETHOD(QueryInterface)(REFIID, void**) override { return E_NOINTERFACE; }
    STDMETHOD_(ULONG, AddRef)() override { return ++refs; }
    STDMETHOD_(ULONG, Release)() override { auto n = --refs; if (!n) delete this; return n; }
    STDMETHOD(GetCapabilities)(LPDIDEVCAPS c) override { c->dwDevType = teclado ? DI8DEVTYPE_KEYBOARD : DI8DEVTYPE_GAMEPAD; return DI_OK; }
    STDMETHOD(EnumObjects)(LPDIENUMDEVICEOBJECTSCALLBACKW, LPVOID, DWORD) override { return DI_OK; }
    STDMETHOD(GetProperty)(REFGUID id, LPDIPROPHEADER p) override {
        // Dois eixos de vara, o Z dos gatilhos, e nenhum outro.
        if (&id != &DIPROP_RANGE || p->dwHow != DIPH_BYOFFSET || p->dwObj > 8) return DIERR_OBJECTNOTFOUND;
        auto r = reinterpret_cast<DIPROPRANGE*>(p); r->lMin = 0; r->lMax = 65535; return DI_OK;
    }
    STDMETHOD(SetProperty)(REFGUID, LPCDIPROPHEADER) override { return DI_OK; }
    STDMETHOD(Acquire)() override { return DI_OK; }
    STDMETHOD(Unacquire)() override { return DI_OK; }
    void andar() { bool agora = apertado(); if (agora != antes) { antes = agora; DIDEVICEOBJECTDATA d{}; d.dwOfs = DIJOFS_BUTTON0; d.dwData = agora ? 0x80 : 0; fila.push_back(d); } }
    STDMETHOD(GetDeviceState)(DWORD n, LPVOID out) override {
        ZeroMemory(out, n); if (teclado) return DI_OK;
        auto s = static_cast<DIJOYSTATE2*>(out); bool a = apertado();
        s->lX = s->lY = a ? 65535 : 32767; s->lZ = a ? 65535 : 0;
        for (auto& p : s->rgdwPOV) p = DWORD(-1);
        if (a) { s->rgdwPOV[0] = 18000; s->rgbButtons[0] = 0x80; }
        return DI_OK;
    }
    STDMETHOD(GetDeviceData)(DWORD, LPDIDEVICEOBJECTDATA o, LPDWORD n, DWORD) override {
        andar(); DWORD k = DWORD(std::min<size_t>(*n, fila.size()));
        if (o) std::copy(fila.begin(), fila.begin() + k, o);
        fila.erase(fila.begin(), fila.begin() + k); *n = k; return DI_OK;
    }
    STDMETHOD(SetDataFormat)(LPCDIDATAFORMAT) override { return DI_OK; }
    STDMETHOD(SetEventNotification)(HANDLE) override { return DI_OK; }
    STDMETHOD(SetCooperativeLevel)(HWND, DWORD) override { return DI_OK; }
    STDMETHOD(GetObjectInfo)(LPDIDEVICEOBJECTINSTANCEW, DWORD, DWORD) override { return E_NOTIMPL; }
    STDMETHOD(GetDeviceInfo)(LPDIDEVICEINSTANCEW) override { return E_NOTIMPL; }
    STDMETHOD(RunControlPanel)(HWND, DWORD) override { return E_NOTIMPL; }
    STDMETHOD(Initialize)(HINSTANCE, DWORD, REFGUID) override { return DI_OK; }
    STDMETHOD(CreateEffect)(REFGUID, LPCDIEFFECT, LPDIRECTINPUTEFFECT*, LPUNKNOWN) override { return E_NOTIMPL; }
    STDMETHOD(EnumEffects)(LPDIENUMEFFECTSCALLBACKW, LPVOID, DWORD) override { return E_NOTIMPL; }
    STDMETHOD(GetEffectInfo)(LPDIEFFECTINFOW, REFGUID) override { return E_NOTIMPL; }
    STDMETHOD(GetForceFeedbackState)(LPDWORD) override { return E_NOTIMPL; }
    STDMETHOD(SendForceFeedbackCommand)(DWORD) override { return E_NOTIMPL; }
    STDMETHOD(EnumCreatedEffectObjects)(LPDIENUMCREATEDEFFECTOBJECTSCALLBACK, LPVOID, DWORD) override { return E_NOTIMPL; }
    STDMETHOD(Escape)(LPDIEFFESCAPE) override { return E_NOTIMPL; }
    STDMETHOD(Poll)() override { andar(); return DI_OK; }
    STDMETHOD(SendDeviceData)(DWORD, LPCDIDEVICEOBJECTDATA, LPDWORD, DWORD) override { return E_NOTIMPL; }
    STDMETHOD(EnumEffectsInFile)(LPCWSTR, LPDIENUMEFFECTSINFILECALLBACK, LPVOID, DWORD) override { return E_NOTIMPL; }
    STDMETHOD(WriteEffectToFile)(LPCWSTR, DWORD, LPDIFILEEFFECT, DWORD) override { return E_NOTIMPL; }
    STDMETHOD(BuildActionMap)(LPDIACTIONFORMATW, LPCWSTR, DWORD) override { return E_NOTIMPL; }
    STDMETHOD(SetActionMap)(LPDIACTIONFORMATW, LPCWSTR, DWORD) override { return E_NOTIMPL; }
    STDMETHOD(GetImageInfo)(LPDIDEVICEIMAGEINFOHEADERW) override { return E_NOTIMPL; }
    virtual ~Aparelho() = default;
};
struct Entrada : IDirectInput8W {
    STDMETHOD(QueryInterface)(REFIID, void**) override { return E_NOINTERFACE; }
    STDMETHOD_(ULONG, AddRef)() override { return 1; }
    STDMETHOD_(ULONG, Release)() override { return 1; }
    STDMETHOD(CreateDevice)(REFGUID id, LPDIRECTINPUTDEVICE8W* d, LPUNKNOWN) override { *d = new Aparelho(id == GUID_SysKeyboard); return DI_OK; }
    STDMETHOD(EnumDevices)(DWORD, LPDIENUMDEVICESCALLBACKW f, LPVOID p, DWORD) override {
        DIDEVICEINSTANCEW i{sizeof i}; i.guidInstance = {1, 2, 3}; i.guidProduct.Data1 = 0x02EA045E; f(&i, p); return DI_OK;
    }
    STDMETHOD(GetDeviceStatus)(REFGUID) override { return DI_OK; }
    STDMETHOD(RunControlPanel)(HWND, DWORD) override { return E_NOTIMPL; }
    STDMETHOD(Initialize)(HINSTANCE, DWORD) override { return DI_OK; }
    STDMETHOD(FindDevice)(REFGUID, LPCWSTR, LPGUID) override { return E_NOTIMPL; }
    STDMETHOD(EnumDevicesBySemantics)(LPCWSTR, LPDIACTIONFORMATW, LPDIENUMDEVICESBYSEMANTICSCBW, LPVOID, DWORD) override { return E_NOTIMPL; }
    STDMETHOD(ConfigureDevices)(LPDICONFIGUREDEVICESCALLBACK, LPDICONFIGUREDEVICESPARAMSW, DWORD, LPVOID) override { return E_NOTIMPL; }
};
extern "C" HRESULT WINAPI FalsoDirectInput(HINSTANCE, DWORD, REFIID, void** out, LPUNKNOWN) { static Entrada e; *out = &e; return DI_OK; }
/* GameInput (o do Windows): cada mudança é uma leitura nova, e a história fica guardada. */
struct Leitura : IGameInputReading {
    std::atomic<ULONG> refs{1}; bool a; explicit Leitura(bool v) : a(v) {}
    virtual ~Leitura() = default;
    IFACEMETHOD(QueryInterface)(REFIID id, void** o) override { if (id == __uuidof(IGameInputReading) || id == __uuidof(IUnknown)) { *o = this; ++refs; return S_OK; } *o = nullptr; return E_NOINTERFACE; }
    IFACEMETHOD_(ULONG, AddRef)() override { return ++refs; }
    IFACEMETHOD_(ULONG, Release)() override { auto n = --refs; if (!n) delete this; return n; }
    IFACEMETHOD_(GameInputKind, GetInputKind)() override { return GameInputKindGamepad; }
    IFACEMETHOD_(uint64_t, GetSequenceNumber)(GameInputKind) override { return 0; }
    IFACEMETHOD_(uint64_t, GetTimestamp)() override { return 0; }
    IFACEMETHOD_(void, GetDevice)(IGameInputDevice** d) override { *d = nullptr; }
    IFACEMETHOD_(bool, GetRawReport)(IGameInputRawDeviceReport**) override { return false; }
    IFACEMETHOD_(uint32_t, GetControllerAxisCount)() override { return 0; }
    IFACEMETHOD_(uint32_t, GetControllerAxisState)(uint32_t, float*) override { return 0; }
    IFACEMETHOD_(uint32_t, GetControllerButtonCount)() override { return 0; }
    IFACEMETHOD_(uint32_t, GetControllerButtonState)(uint32_t, bool*) override { return 0; }
    IFACEMETHOD_(uint32_t, GetControllerSwitchCount)() override { return 0; }
    IFACEMETHOD_(uint32_t, GetControllerSwitchState)(uint32_t, GameInputSwitchPosition*) override { return 0; }
    IFACEMETHOD_(uint32_t, GetKeyCount)() override { return 0; }
    IFACEMETHOD_(uint32_t, GetKeyState)(uint32_t, GameInputKeyState*) override { return 0; }
    IFACEMETHOD_(bool, GetMouseState)(GameInputMouseState*) override { return false; }
    IFACEMETHOD_(uint32_t, GetTouchCount)() override { return 0; }
    IFACEMETHOD_(uint32_t, GetTouchState)(uint32_t, GameInputTouchState*) override { return 0; }
    IFACEMETHOD_(bool, GetMotionState)(GameInputMotionState*) override { return false; }
    IFACEMETHOD_(bool, GetArcadeStickState)(GameInputArcadeStickState*) override { return false; }
    IFACEMETHOD_(bool, GetFlightStickState)(GameInputFlightStickState*) override { return false; }
    IFACEMETHOD_(bool, GetGamepadState)(GameInputGamepadState* s) override { *s = {}; if (a) { s->buttons = GameInputGamepadA; s->leftTrigger = 1; s->leftThumbstickX = 1; } return true; }
    IFACEMETHOD_(bool, GetRacingWheelState)(GameInputRacingWheelState*) override { return false; }
    IFACEMETHOD_(bool, GetUiNavigationState)(GameInputUiNavigationState*) override { return false; }
};
struct Jogo : IGameInput {
    std::mutex m; std::vector<Leitura*> historia{new Leitura(false)};
    void andar() { bool a = apertado(); if (historia.back()->a != a) historia.push_back(new Leitura(a)); }
    IFACEMETHOD(QueryInterface)(REFIID, void** o) override { *o = nullptr; return E_NOINTERFACE; }
    IFACEMETHOD_(ULONG, AddRef)() override { return 1; }
    IFACEMETHOD_(ULONG, Release)() override { return 1; }
    IFACEMETHOD_(uint64_t, GetCurrentTimestamp)() override { return 0; }
    IFACEMETHOD(GetCurrentReading)(GameInputKind, IGameInputDevice*, IGameInputReading** o) override {
        std::lock_guard l(m); andar(); *o = historia.back(); (*o)->AddRef(); return S_OK;
    }
    IFACEMETHOD(GetNextReading)(IGameInputReading* r, GameInputKind, IGameInputDevice*, IGameInputReading** o) override {
        std::lock_guard l(m); andar(); *o = nullptr;
        for (size_t i = 0; i + 1 < historia.size(); ++i) if (historia[i] == r) { *o = historia[i + 1]; (*o)->AddRef(); return S_OK; }
        return HRESULT(0x838A0003);
    }
    IFACEMETHOD(GetPreviousReading)(IGameInputReading*, GameInputKind, IGameInputDevice*, IGameInputReading**) override { return E_NOTIMPL; }
    IFACEMETHOD(GetTemporalReading)(uint64_t, IGameInputDevice*, IGameInputReading**) override { return E_NOTIMPL; }
    IFACEMETHOD(RegisterReadingCallback)(IGameInputDevice*, GameInputKind, float, void*, GameInputReadingCallback, GameInputCallbackToken*) override { return E_NOTIMPL; }
    IFACEMETHOD(RegisterDeviceCallback)(IGameInputDevice*, GameInputKind, GameInputDeviceStatus, GameInputEnumerationKind, void*, GameInputDeviceCallback, GameInputCallbackToken*) override { return E_NOTIMPL; }
    IFACEMETHOD(RegisterSystemButtonCallback)(IGameInputDevice*, GameInputSystemButtons, void*, GameInputSystemButtonCallback, GameInputCallbackToken*) override { return E_NOTIMPL; }
    IFACEMETHOD(RegisterKeyboardLayoutCallback)(IGameInputDevice*, void*, GameInputKeyboardLayoutCallback, GameInputCallbackToken*) override { return E_NOTIMPL; }
    IFACEMETHOD_(void, StopCallback)(GameInputCallbackToken) override {}
    IFACEMETHOD_(bool, UnregisterCallback)(GameInputCallbackToken, uint64_t) override { return true; }
    IFACEMETHOD(CreateDispatcher)(IGameInputDispatcher**) override { return E_NOTIMPL; }
    IFACEMETHOD(CreateAggregateDevice)(GameInputKind, IGameInputDevice**) override { return E_NOTIMPL; }
    IFACEMETHOD(FindDeviceFromId)(APP_LOCAL_DEVICE_ID const*, IGameInputDevice**) override { return E_NOTIMPL; }
    IFACEMETHOD(FindDeviceFromObject)(IUnknown*, IGameInputDevice**) override { return E_NOTIMPL; }
    IFACEMETHOD(FindDeviceFromPlatformHandle)(HANDLE, IGameInputDevice**) override { return E_NOTIMPL; }
    IFACEMETHOD(FindDeviceFromPlatformString)(LPCWSTR, IGameInputDevice**) override { return E_NOTIMPL; }
    IFACEMETHOD(EnableOemDeviceSupport)(uint16_t, uint16_t, uint8_t, uint8_t) override { return E_NOTIMPL; }
    IFACEMETHOD_(void, SetFocusPolicy)(GameInputFocusPolicy) override {}
};
extern "C" HRESULT WINAPI FalsoGameInput(IGameInput** o) { static Jogo j; *o = &j; return S_OK; }
