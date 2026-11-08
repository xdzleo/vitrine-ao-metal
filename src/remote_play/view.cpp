// Native client window for Vitrine. The lowlat decoder lends shared D3D11
// textures; this draws them on their own GPU and returns only after the GPU
// has finished reading the lease. No browser, software RGB copy or SDK DLL.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <windowsx.h>
#include <d3d11.h>
#include <dxgi1_2.h>
#include <d3dcompiler.h>
#include <xinput.h>
#include <wrl/client.h>
#include <array>
#include <algorithm>
#include <cstdint>
#include <cstring>
#include <memory>
using Microsoft::WRL::ComPtr;

struct Input { uint32_t kind; int32_t a,b,c,d; };
struct Picture { uint64_t textures[3]; int32_t high; uint32_t low,allocation,width,height,flags,rotation; };
static void check(HRESULT hr) { if (FAILED(hr)) throw hr; }
static const char SHADER[] = R"(
Texture2D<float4> Y:register(t0); Texture2D<float4> UV:register(t1); Texture2D<float4> V:register(t2);
SamplerState S:register(s0); cbuffer Settings:register(b0) { float4 settings; };
struct Pixel { float4 p:SV_Position; float2 t:TEXCOORD; };
Pixel vs(uint i:SV_VertexID) { Pixel p; float2 t=float2((i<<1)&2,i&2); p.t=t; p.p=float4(t.x*2-1,1-t.y*2,0,1); return p; }
float4 ps(Pixel p):SV_Target {
    float2 t=p.t;
    if(settings.w==1) t=float2(p.t.y,1-p.t.x);
    if(settings.w==2) t=1-p.t;
    if(settings.w==3) t=float2(1-p.t.y,p.t.x);
    float y=Y.Sample(S,t).r; float2 uv=UV.Sample(S,t).rg;
    if(settings.y>0) uv.y=V.Sample(S,t).r;
    float scale=settings.z>0?65535.0/65472.0:1.0;
    y*=scale; uv*=scale;
    if(settings.x<0.5) { y=(y-16.0/255.0)*255.0/219.0; uv=(uv-128.0/255.0)*255.0/224.0; }
    else uv-=128.0/255.0;
    return float4(saturate(y+1.5748*uv.y),saturate(y-0.187324*uv.x-0.468124*uv.y),saturate(y+1.8556*uv.x),1);
})";

struct Renderer {
    ComPtr<ID3D11Device> device; ComPtr<ID3D11DeviceContext> context;
    ComPtr<IDXGISwapChain1> swap; ComPtr<ID3D11RenderTargetView> target;
    ComPtr<ID3D11VertexShader> vs; ComPtr<ID3D11PixelShader> ps;
    ComPtr<ID3D11SamplerState> sampler; ComPtr<ID3D11Buffer> constants;
    ComPtr<ID3D11Query> done;
    std::array<ComPtr<ID3D11ShaderResourceView>,3> sources;
    uint64_t handles[3]{}; uint32_t allocation=0;
    int32_t high=0; uint32_t low=0; UINT w=0,h=0;
    Renderer(HWND window, int32_t adapter_high, uint32_t adapter_low, bool specific) : high(adapter_high),low(adapter_low) {
        ComPtr<IDXGIFactory2> factory; check(CreateDXGIFactory1(IID_PPV_ARGS(&factory)));
        ComPtr<IDXGIAdapter1> adapter;
        if(specific) {
            for(UINT i=0;;i++) {
                ComPtr<IDXGIAdapter1> found;
                if(FAILED(factory->EnumAdapters1(i,&found))) break;
                DXGI_ADAPTER_DESC1 d{}; check(found->GetDesc1(&d));
                if(d.AdapterLuid.HighPart==high && d.AdapterLuid.LowPart==low) { adapter=found;break; }
            }
            if(!adapter) throw E_NOINTERFACE;
        }
        check(D3D11CreateDevice(adapter.Get(),adapter?D3D_DRIVER_TYPE_UNKNOWN:D3D_DRIVER_TYPE_HARDWARE,nullptr,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&device,nullptr,&context));
        ComPtr<IDXGIDevice1> latency; check(device.As(&latency)); check(latency->SetMaximumFrameLatency(1));
        DXGI_SWAP_CHAIN_DESC1 desc{}; desc.Format=DXGI_FORMAT_B8G8R8A8_UNORM;desc.SampleDesc.Count=1;
        desc.BufferUsage=DXGI_USAGE_RENDER_TARGET_OUTPUT;desc.BufferCount=2;desc.SwapEffect=DXGI_SWAP_EFFECT_FLIP_DISCARD;
        check(factory->CreateSwapChainForHwnd(device.Get(),window,&desc,nullptr,nullptr,&swap));
        factory->MakeWindowAssociation(window,DXGI_MWA_NO_ALT_ENTER);
        ComPtr<ID3DBlob> vb,pb,errors;
        check(D3DCompile(SHADER,sizeof(SHADER)-1,nullptr,nullptr,nullptr,"vs","vs_5_0",D3DCOMPILE_OPTIMIZATION_LEVEL3,0,&vb,&errors));
        check(D3DCompile(SHADER,sizeof(SHADER)-1,nullptr,nullptr,nullptr,"ps","ps_5_0",D3DCOMPILE_OPTIMIZATION_LEVEL3,0,&pb,&errors));
        check(device->CreateVertexShader(vb->GetBufferPointer(),vb->GetBufferSize(),nullptr,&vs));
        check(device->CreatePixelShader(pb->GetBufferPointer(),pb->GetBufferSize(),nullptr,&ps));
        D3D11_SAMPLER_DESC sd{};sd.Filter=D3D11_FILTER_MIN_MAG_LINEAR_MIP_POINT;
        sd.AddressU=sd.AddressV=sd.AddressW=D3D11_TEXTURE_ADDRESS_CLAMP;sd.MaxLOD=D3D11_FLOAT32_MAX;
        check(device->CreateSamplerState(&sd,&sampler));
        D3D11_BUFFER_DESC bd{};bd.ByteWidth=16;bd.Usage=D3D11_USAGE_DEFAULT;bd.BindFlags=D3D11_BIND_CONSTANT_BUFFER;
        check(device->CreateBuffer(&bd,nullptr,&constants));
        D3D11_QUERY_DESC qd{};qd.Query=D3D11_QUERY_EVENT;check(device->CreateQuery(&qd,&done));
    }
    void resize(UINT width, UINT height) {
        if(w==width&&h==height) return;
        context->OMSetRenderTargets(0,nullptr,nullptr);target.Reset();
        check(swap->ResizeBuffers(0,width,height,DXGI_FORMAT_UNKNOWN,0));
        ComPtr<ID3D11Texture2D> back;check(swap->GetBuffer(0,IID_PPV_ARGS(&back)));
        check(device->CreateRenderTargetView(back.Get(),nullptr,&target));w=width;h=height;
    }
    RECT draw(HWND window,const Picture& p,bool present) {
        RECT rect{};GetClientRect(window,&rect);const UINT width=std::max<LONG>(rect.right,1),height=std::max<LONG>(rect.bottom,1);
        resize(width,height);
        if(allocation!=p.allocation || std::memcmp(handles,p.textures,sizeof(handles))!=0) {
            context->PSSetShaderResources(0,0,nullptr);
            for(size_t i=0;i<3;i++) {
                sources[i].Reset();
                if(p.textures[i]) {
                    ComPtr<ID3D11Texture2D> plane;
                    check(device->OpenSharedResource(reinterpret_cast<HANDLE>(static_cast<uintptr_t>(p.textures[i])),IID_PPV_ARGS(&plane)));
                    check(device->CreateShaderResourceView(plane.Get(),nullptr,&sources[i]));
                }
            }
            std::memcpy(handles,p.textures,sizeof(handles));allocation=p.allocation;
        }
        if(!sources[0]||!sources[1]) throw E_INVALIDARG;
        const float black[4]={0,0,0,1};context->ClearRenderTargetView(target.Get(),black);
        const bool quarter=p.rotation==1||p.rotation==3;
        const float picture_w=static_cast<float>(quarter?p.height:p.width),picture_h=static_cast<float>(quarter?p.width:p.height);
        const float scale=std::min(width/picture_w,height/picture_h);
        const float dw=picture_w*scale,dh=picture_h*scale;
        D3D11_VIEWPORT viewport{(width-dw)/2,(height-dh)/2,dw,dh,0,1};context->RSSetViewports(1,&viewport);
        const float flags[4]={float(p.flags&1),float((p.flags>>1)&1),float((p.flags>>2)&1),float(p.rotation)};
        context->UpdateSubresource(constants.Get(),0,nullptr,flags,0,0);
        ID3D11RenderTargetView* rt=target.Get();context->OMSetRenderTargets(1,&rt,nullptr);
        ID3D11Buffer* cb=constants.Get();context->PSSetConstantBuffers(0,1,&cb);
        ID3D11ShaderResourceView* srvs[3]={sources[0].Get(),sources[1].Get(),sources[2].Get()};context->PSSetShaderResources(0,3,srvs);
        ID3D11SamplerState* smp=sampler.Get();context->PSSetSamplers(0,1,&smp);
        context->VSSetShader(vs.Get(),nullptr,0);context->PSSetShader(ps.Get(),nullptr,0);
        context->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);context->Draw(3,0);
        // The decoder may reuse its slot as soon as Rust releases it. The
        // event covers its last read, with a bound also on a lost device.
        ID3D11ShaderResourceView* empty[3]{};context->PSSetShaderResources(0,3,empty);
        context->End(done.Get());context->Flush();
        BOOL ready=FALSE;const ULONGLONG until=GetTickCount64()+1000;
        while(!ready) { check(context->GetData(done.Get(),&ready,sizeof(ready),0));if(GetTickCount64()>until)throw DXGI_ERROR_DEVICE_HUNG;if(!ready)SwitchToThread(); }
        if(present) check(swap->Present(0,0));
        return RECT{LONG(viewport.TopLeftX),LONG(viewport.TopLeftY),LONG(viewport.TopLeftX+dw),LONG(viewport.TopLeftY+dh)};
    }
};

static uint32_t usage(WPARAM key,LPARAM param) {
    if(key>='A'&&key<='Z')return 4+uint32_t(key-'A');
    if(key>='1'&&key<='9')return 30+uint32_t(key-'1');if(key=='0')return 39;
    if(key>=VK_F1&&key<=VK_F12)return 58+uint32_t(key-VK_F1);
    if(key>=VK_NUMPAD1&&key<=VK_NUMPAD9)return 89+uint32_t(key-VK_NUMPAD1);
    const bool ext=(param&(1LL<<24))!=0;
    switch(key) {
        case VK_RETURN:return ext?88:40;case VK_ESCAPE:return 41;case VK_BACK:return 42;case VK_TAB:return 43;case VK_SPACE:return 44;
        case VK_OEM_MINUS:return 45;case VK_OEM_PLUS:return 46;case VK_OEM_4:return 47;case VK_OEM_6:return 48;case VK_OEM_5:return 49;
        case VK_OEM_1:return 51;case VK_OEM_7:return 52;case VK_OEM_3:return 53;case VK_OEM_COMMA:return 54;case VK_OEM_PERIOD:return 55;case VK_OEM_2:return 56;
        case VK_CAPITAL:return 57;case VK_SNAPSHOT:return 70;case VK_SCROLL:return 71;case VK_PAUSE:return 72;case VK_INSERT:return 73;case VK_HOME:return 74;
        case VK_PRIOR:return 75;case VK_DELETE:return 76;case VK_END:return 77;case VK_NEXT:return 78;case VK_RIGHT:return 79;case VK_LEFT:return 80;case VK_DOWN:return 81;case VK_UP:return 82;
        case VK_NUMLOCK:return 83;case VK_DIVIDE:return 84;case VK_MULTIPLY:return 85;case VK_SUBTRACT:return 86;case VK_ADD:return 87;case VK_NUMPAD0:return 98;case VK_DECIMAL:return 99;
        case VK_OEM_102:return 100;case VK_APPS:return 101;
        case VK_CONTROL:return ext?228:224;case VK_SHIFT:return ((param>>16)&0xff)==0x36?229:225;case VK_MENU:return ext?230:226;case VK_LWIN:return 227;case VK_RWIN:return 231;
        default:return 0;
    }
}
static uint32_t mods() {
    uint32_t m=0;
    const int keys[8]={VK_LSHIFT,VK_RSHIFT,VK_LCONTROL,VK_RCONTROL,VK_LMENU,VK_RMENU,VK_LWIN,VK_RWIN};
    const uint32_t bits[8]={1,2,64,128,256,512,1024,2048};
    for(unsigned i=0;i<8;i++)if(GetKeyState(keys[i])&0x8000)m|=bits[i];
    if(GetKeyState(VK_CAPITAL)&1)m|=8192;if(GetKeyState(VK_NUMLOCK)&1)m|=4096;return m;
}
struct Window {
    HWND hwnd=nullptr;bool alive=true,visible=false,full=false,relative=false;RECT saved{},viewport{};
    std::unique_ptr<Renderer> renderer;
    std::array<Input,512> input{};size_t used=0;uint32_t fw=1,fh=1;
    void emit(Input e) { if(used==input.size()){used=1;input[0]={5,0,0,0,0};return;}input[used++]=e; }
    void relative_mode(bool on) {
        if(relative==on)return;relative=on;
        if(on){RECT r{};GetClientRect(hwnd,&r);MapWindowPoints(hwnd,nullptr,reinterpret_cast<POINT*>(&r),2);ClipCursor(&r);ShowCursor(FALSE);}
        else {ClipCursor(nullptr);ShowCursor(TRUE);}
    }
    void fullscreen() {
        full=!full;
        if(full){GetWindowRect(hwnd,&saved);MONITORINFO mi{sizeof(mi)};GetMonitorInfoW(MonitorFromWindow(hwnd,MONITOR_DEFAULTTONEAREST),&mi);
            SetWindowLongPtrW(hwnd,GWL_STYLE,WS_POPUP|WS_VISIBLE);SetWindowPos(hwnd,HWND_TOP,mi.rcMonitor.left,mi.rcMonitor.top,mi.rcMonitor.right-mi.rcMonitor.left,mi.rcMonitor.bottom-mi.rcMonitor.top,SWP_FRAMECHANGED);}
        else {SetWindowLongPtrW(hwnd,GWL_STYLE,WS_OVERLAPPEDWINDOW|WS_VISIBLE);SetWindowPos(hwnd,nullptr,saved.left,saved.top,saved.right-saved.left,saved.bottom-saved.top,SWP_NOZORDER|SWP_FRAMECHANGED);}
    }
    ~Window(){if(relative)relative_mode(false);if(hwnd&&IsWindow(hwnd))DestroyWindow(hwnd);}
};
static LRESULT CALLBACK proc(HWND hwnd,UINT msg,WPARAM wp,LPARAM lp) {
    Window* w=reinterpret_cast<Window*>(GetWindowLongPtrW(hwnd,GWLP_USERDATA));
    if(msg==WM_NCCREATE){w=static_cast<Window*>(reinterpret_cast<CREATESTRUCTW*>(lp)->lpCreateParams);SetWindowLongPtrW(hwnd,GWLP_USERDATA,reinterpret_cast<LONG_PTR>(w));w->hwnd=hwnd;}
    if(!w)return DefWindowProcW(hwnd,msg,wp,lp);
    const int x=GET_X_LPARAM(lp),y=GET_Y_LPARAM(lp);
    switch(msg) {
        case WM_CLOSE:w->alive=false;ShowWindow(hwnd,SW_HIDE);return 0;
        case WM_KILLFOCUS:w->emit({5,0,0,0,0});w->relative_mode(false);ReleaseCapture();return 0;
        case WM_KEYDOWN:case WM_KEYUP:case WM_SYSKEYDOWN:case WM_SYSKEYUP:{
            if(wp==VK_F4&&(GetKeyState(VK_MENU)&0x8000))return DefWindowProcW(hwnd,msg,wp,lp);
            const bool down=msg==WM_KEYDOWN||msg==WM_SYSKEYDOWN;
            if(down && wp=='F' && (GetKeyState(VK_CONTROL)&0x8000) && (GetKeyState(VK_SHIFT)&0x8000)) {w->fullscreen();return 0;}
            const auto code=usage(wp,lp);if(code)w->emit({1,int32_t(code),int32_t(mods()),down?1:0,0});return 0;}
        case WM_MOUSEMOVE:if(!w->relative)w->emit({3,x,y,0,0});return 0;
        case WM_LBUTTONDOWN:case WM_LBUTTONUP:case WM_RBUTTONDOWN:case WM_RBUTTONUP:case WM_MBUTTONDOWN:case WM_MBUTTONUP:case WM_XBUTTONDOWN:case WM_XBUTTONUP:{
            const bool down=msg==WM_LBUTTONDOWN||msg==WM_RBUTTONDOWN||msg==WM_MBUTTONDOWN||msg==WM_XBUTTONDOWN;
            int b=(msg==WM_LBUTTONDOWN||msg==WM_LBUTTONUP)?1:(msg==WM_RBUTTONDOWN||msg==WM_RBUTTONUP)?3:(msg==WM_MBUTTONDOWN||msg==WM_MBUTTONUP)?2:GET_XBUTTON_WPARAM(wp)==XBUTTON1?4:5;
            if(down)SetCapture(hwnd);else if(!(wp&(MK_LBUTTON|MK_RBUTTON|MK_MBUTTON|MK_XBUTTON1|MK_XBUTTON2)))ReleaseCapture();
            w->emit({2,b,down?1:0,x,y});return 0;}
        case WM_MOUSEWHEEL:w->emit({4,0,GET_WHEEL_DELTA_WPARAM(wp),0,0});return 0;
        case WM_MOUSEHWHEEL:w->emit({4,GET_WHEEL_DELTA_WPARAM(wp),0,0,0});return 0;
        case WM_INPUT:if(w->relative){UINT n=sizeof(RAWINPUT);RAWINPUT raw{};if(GetRawInputData(reinterpret_cast<HRAWINPUT>(lp),RID_INPUT,&raw,&n,sizeof(RAWINPUTHEADER))==n&&raw.header.dwType==RIM_TYPEMOUSE)w->emit({3,raw.data.mouse.lLastX,raw.data.mouse.lLastY,1,0});}break;
    }
    return DefWindowProcW(hwnd,msg,wp,lp);
}
extern "C" int vitrine_remote_open(bool visible,void** output) {
    try {
        auto w=std::make_unique<Window>();w->visible=visible;
        WNDCLASSW wc{};wc.lpfnWndProc=proc;wc.hInstance=GetModuleHandleW(nullptr);wc.hCursor=LoadCursorW(nullptr,MAKEINTRESOURCEW(32512));wc.lpszClassName=L"VitrineLowlatClient";
        RegisterClassW(&wc);
        if(!CreateWindowExW(0,wc.lpszClassName,L"Vitrine · Jogo remoto · Ctrl+Shift+F tela cheia · Alt+F4 desconecta",WS_OVERLAPPEDWINDOW,CW_USEDEFAULT,CW_USEDEFAULT,1280,760,nullptr,nullptr,wc.hInstance,w.get()))return -1;
        if(visible){RAWINPUTDEVICE mouse{1,2,0,w->hwnd};RegisterRawInputDevices(&mouse,1,sizeof(mouse));ShowWindow(w->hwnd,SW_SHOW);}
        *output=w.release();return 0;
    }catch(...){return -2;}
}
extern "C" int vitrine_remote_poll(void* ptr,Input* inputs,uint32_t capacity,int32_t* viewport) {
    auto& w=*static_cast<Window*>(ptr);MSG msg{};unsigned count=0;
    while(count++<512&&PeekMessageW(&msg,nullptr,0,0,PM_REMOVE)){TranslateMessage(&msg);DispatchMessageW(&msg);}
    if(!w.alive)return -1;
    const size_t n=std::min<size_t>(capacity,w.used);std::copy_n(w.input.begin(),n,inputs);
    std::move(w.input.begin()+n,w.input.begin()+w.used,w.input.begin());w.used-=n;
    viewport[0]=w.viewport.left;viewport[1]=w.viewport.top;viewport[2]=std::max<LONG>(1,w.viewport.right-w.viewport.left);viewport[3]=std::max<LONG>(1,w.viewport.bottom-w.viewport.top);
    return static_cast<int>(n);
}
extern "C" int vitrine_remote_draw(void* ptr,const Picture* p) {
    try {
        auto& w=*static_cast<Window*>(ptr);if(IsIconic(w.hwnd))return 0;
        if(!w.renderer||w.renderer->high!=p->high||w.renderer->low!=p->low)w.renderer=std::make_unique<Renderer>(w.hwnd,p->high,p->low,true);
        w.viewport=w.renderer->draw(w.hwnd,*p,true);return 0;
    }catch(HRESULT hr){return static_cast<int>(hr);}catch(...){return -1;}
}
extern "C" bool vitrine_remote_focused(void* ptr){auto& w=*static_cast<Window*>(ptr);return w.visible&&GetForegroundWindow()==w.hwnd;}
extern "C" void vitrine_remote_relative(void* ptr,bool on){auto& w=*static_cast<Window*>(ptr);w.relative_mode(on&&GetForegroundWindow()==w.hwnd);}
extern "C" void vitrine_remote_close(void* ptr){delete static_cast<Window*>(ptr);}

// A real hidden-window GPU gate: create two shared planes, use the same
// renderer and synchronization, then read the center pixel back.
extern "C" int vitrine_remote_render_test() {
    try {
        void* ptr=nullptr;if(vitrine_remote_open(false,&ptr)!=0)return 1;std::unique_ptr<Window>w(static_cast<Window*>(ptr));
        Renderer r(w->hwnd,0,0,false);std::array<ComPtr<ID3D11Texture2D>,2> textures;
        const uint8_t y[4]={126,126,126,126},uv[2]={128,128};Picture p{};p.width=2;p.height=2;p.allocation=1;
        for(unsigned i=0;i<2;i++){
            D3D11_TEXTURE2D_DESC d{};d.Width=i?1:2;d.Height=i?1:2;d.MipLevels=1;d.ArraySize=1;d.Format=i?DXGI_FORMAT_R8G8_UNORM:DXGI_FORMAT_R8_UNORM;
            d.SampleDesc.Count=1;d.Usage=D3D11_USAGE_DEFAULT;d.BindFlags=D3D11_BIND_SHADER_RESOURCE;d.MiscFlags=D3D11_RESOURCE_MISC_SHARED;
            D3D11_SUBRESOURCE_DATA data{};data.pSysMem=i?uv:y;data.SysMemPitch=2;check(r.device->CreateTexture2D(&d,&data,&textures[i]));
            ComPtr<IDXGIResource> resource;check(textures[i].As(&resource));HANDLE handle=nullptr;check(resource->GetSharedHandle(&handle));p.textures[i]=reinterpret_cast<uintptr_t>(handle);
        }
        // A shared handle names another resource object: the initial upload
        // must reach the GPU before it is opened, as a decoder's fence would.
        {D3D11_QUERY_DESC qd{D3D11_QUERY_EVENT,0};ComPtr<ID3D11Query> q;check(r.device->CreateQuery(&qd,&q));r.context->End(q.Get());r.context->Flush();
         BOOL ready=FALSE;const ULONGLONG until=GetTickCount64()+1000;while(!ready){check(r.context->GetData(q.Get(),&ready,sizeof(ready),0));if(GetTickCount64()>until)return 4;if(!ready)SwitchToThread();}}
        r.draw(w->hwnd,p,false);ComPtr<ID3D11Texture2D> back;check(r.swap->GetBuffer(0,IID_PPV_ARGS(&back)));
        D3D11_TEXTURE2D_DESC d{};back->GetDesc(&d);d.BindFlags=0;d.MiscFlags=0;d.Usage=D3D11_USAGE_STAGING;d.CPUAccessFlags=D3D11_CPU_ACCESS_READ;
        ComPtr<ID3D11Texture2D> read;check(r.device->CreateTexture2D(&d,nullptr,&read));r.context->CopyResource(read.Get(),back.Get());
        D3D11_MAPPED_SUBRESOURCE mapped{};check(r.context->Map(read.Get(),0,D3D11_MAP_READ,0,&mapped));
        const uint8_t* pixel=static_cast<uint8_t*>(mapped.pData)+(d.Height/2)*mapped.RowPitch+(d.Width/2)*4;
        const bool ok=pixel[0]>=124&&pixel[0]<=132&&pixel[1]>=124&&pixel[1]<=132&&pixel[2]>=124&&pixel[2]<=132&&pixel[3]==255;
        // On failure the BGR it drew, so the test says what was wrong.
        const int seen=0x40000000|(pixel[0]<<16)|(pixel[1]<<8)|pixel[2];r.context->Unmap(read.Get(),0);return ok?0:seen;
    }catch(HRESULT hr){return static_cast<int>(hr);}catch(...){return 3;}
}
