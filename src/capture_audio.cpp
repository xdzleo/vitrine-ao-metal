// Process-scoped WASAPI loopback. No microphone or whole-desktop audio fallback.
#include <windows.h>
#include <audioclient.h>
#include <audioclientactivationparams.h>
#include <mmdeviceapi.h>
#include <wrl.h>
#include <new>
#include <cstring>
using Microsoft::WRL::ComPtr;
class Activation final : public Microsoft::WRL::RuntimeClass<
    Microsoft::WRL::RuntimeClassFlags<Microsoft::WRL::ClassicCom>,
    IActivateAudioInterfaceCompletionHandler, Microsoft::WRL::FtmBase> {
public:
    HANDLE ready=CreateEventW(nullptr,FALSE,FALSE,nullptr);
    HRESULT result=E_PENDING;
    ComPtr<IAudioClient> client;
    AUDIOCLIENT_ACTIVATION_PARAMS params{};
    PROPVARIANT value{};
    ~Activation(){if(ready)CloseHandle(ready);}
    HRESULT STDMETHODCALLTYPE ActivateCompleted(IActivateAudioInterfaceAsyncOperation* op) override {
        HRESULT status=E_FAIL;ComPtr<IUnknown> unknown;
        result=op->GetActivateResult(&status,&unknown);
        if(SUCCEEDED(result))result=status;
        if(SUCCEEDED(result))result=unknown.As(&client);
        SetEvent(ready);return S_OK;
    }
};
struct Audio {
    ComPtr<IAudioClient> client;
    ComPtr<IAudioCaptureClient> capture;
    HANDLE ready=nullptr;
    bool com=false,started=false;
    ~Audio(){if(started)client->Stop();capture.Reset();client.Reset();if(ready)CloseHandle(ready);if(com)CoUninitialize();}
};
extern "C" int vitrine_audio_open(unsigned pid,void** output){
    *output=nullptr;
    auto audio=new(std::nothrow) Audio;if(!audio)return E_OUTOFMEMORY;
    HRESULT hr=CoInitializeEx(nullptr,COINIT_MULTITHREADED);
    if(FAILED(hr)){delete audio;return hr;}audio->com=true;
    auto activation=Microsoft::WRL::Make<Activation>();
    if(!activation||!activation->ready){delete audio;return E_OUTOFMEMORY;}
    activation->params.ActivationType=AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK;
    activation->params.ProcessLoopbackParams.TargetProcessId=pid;
    activation->params.ProcessLoopbackParams.ProcessLoopbackMode=PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE;
    activation->value.vt=VT_BLOB;
    activation->value.blob.cbSize=sizeof(activation->params);
    activation->value.blob.pBlobData=reinterpret_cast<BYTE*>(&activation->params);
    ComPtr<IActivateAudioInterfaceAsyncOperation> operation;
    hr=ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,__uuidof(IAudioClient),&activation->value,activation.Get(),&operation);
    if(SUCCEEDED(hr))hr=WaitForSingleObject(activation->ready,5000)==WAIT_OBJECT_0?activation->result:HRESULT_FROM_WIN32(ERROR_TIMEOUT);
    if(FAILED(hr)){delete audio;return hr;}
    audio->client=activation->client;
    WAVEFORMATEX format{};format.wFormatTag=WAVE_FORMAT_PCM;format.nChannels=2;
    format.nSamplesPerSec=48000;format.wBitsPerSample=16;format.nBlockAlign=4;format.nAvgBytesPerSec=192000;
    hr=audio->client->Initialize(AUDCLNT_SHAREMODE_SHARED,AUDCLNT_STREAMFLAGS_LOOPBACK|AUDCLNT_STREAMFLAGS_EVENTCALLBACK|AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,0,0,&format,nullptr);
    if(SUCCEEDED(hr))hr=audio->client->GetService(IID_PPV_ARGS(&audio->capture));
    audio->ready=CreateEventW(nullptr,FALSE,FALSE,nullptr);
    if(SUCCEEDED(hr)&&!audio->ready)hr=HRESULT_FROM_WIN32(GetLastError());
    if(SUCCEEDED(hr))hr=audio->client->SetEventHandle(audio->ready);
    if(SUCCEEDED(hr))hr=audio->client->Start();
    if(FAILED(hr)){delete audio;return hr;}audio->started=true;*output=audio;return S_OK;
}
extern "C" int vitrine_audio_read(void* pointer,unsigned char* out,unsigned capacity,unsigned* bytes){
    auto audio=static_cast<Audio*>(pointer);*bytes=0;UINT32 count=0;
    HRESULT hr=audio->capture->GetNextPacketSize(&count);if(FAILED(hr))return hr;
    if(!count){WaitForSingleObject(audio->ready,100);hr=audio->capture->GetNextPacketSize(&count);if(FAILED(hr)||!count)return hr;}
    BYTE* data=nullptr;DWORD flags=0;UINT64 position=0,qpc=0;
    hr=audio->capture->GetBuffer(&data,&count,&flags,&position,&qpc);if(FAILED(hr))return hr;
    if(count>capacity/4){audio->capture->ReleaseBuffer(count);return HRESULT_FROM_WIN32(ERROR_INSUFFICIENT_BUFFER);}
    *bytes=count*4;
    if(flags&AUDCLNT_BUFFERFLAGS_SILENT)std::memset(out,0,*bytes);else std::memcpy(out,data,*bytes);
    return audio->capture->ReleaseBuffer(count);
}
extern "C" void vitrine_audio_close(void* pointer){delete static_cast<Audio*>(pointer);}
