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
#include <string>
#include <vector>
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

// A TECLA VAI PELA POSIÇÃO, e não pela letra. O outro PC recebe o código USB da tecla
// física e o teclado configurado LÁ decide o que ela escreve. Tirado da letra (a tabela de
// antes, do teclado americano), o "/ ?" e o ponto do bloco numérico do ABNT2 não existiam, e
// num teclado de outro país as letras saíam trocadas.
// Código USB -> scancode do Windows (E0 no bit 7): a tabela do lowlat (MIT), a mesma do host.
static const uint8_t SET1[240]={
    0x00,0x00,0x00,0x00,0x1e,0x30,0x2e,0x20,0x12,0x21,0x22,0x23,0x17,0x24,0x25,0x26,
    0x32,0x31,0x18,0x19,0x10,0x13,0x1f,0x14,0x16,0x2f,0x11,0x2d,0x15,0x2c,0x02,0x03,
    0x04,0x05,0x06,0x07,0x08,0x09,0x0a,0x0b,0x1c,0x01,0x0e,0x0f,0x39,0x0c,0x0d,0x1a,
    0x1b,0x2b,0x2b,0x27,0x28,0x29,0x33,0x34,0x35,0x3a,0x3b,0x3c,0x3d,0x3e,0x3f,0x40,
    0x41,0x42,0x43,0x44,0x57,0x58,0xb7,0x46,0xc6,0xd2,0xc7,0xc9,0xd3,0xcf,0xd1,0xcd,
    0xcb,0xd0,0xc8,0x45,0xb5,0x37,0x4a,0x4e,0x9c,0x4f,0x50,0x51,0x4b,0x4c,0x4d,0x47,
    0x48,0x49,0x52,0x53,0x56,0xdd,0xde,0x59,0x64,0x65,0x66,0x67,0x68,0x69,0x6a,0x6b,
    0x6c,0x6d,0x6e,0x76,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
    0x00,0x00,0x00,0x00,0x00,0x7e,0x00,0x73,0x70,0x7d,0x79,0x7b,0x5c,0x00,0x00,0x00,
    0xf2,0xf1,0x78,0x77,0x76,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
    0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
    0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
    0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
    0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
    0x1d,0x2a,0x38,0xdb,0x9d,0x36,0xb8,0xdc,0x00,0xde,0xdf,0xe3,0x00,0x00,0x00,0x00
};
static uint32_t usage(WPARAM key,LPARAM param) {
    // Estas o Windows entrega com um scancode que não é o delas.
    switch(key) {
        case VK_SNAPSHOT:return 70;case VK_PAUSE:case VK_CANCEL:return 72;case VK_NUMLOCK:return 83;
        // A tecla Windows abre o Iniciar DESTE PC: mandada também, ficaria presa no outro.
        case VK_LWIN:case VK_RWIN:case VK_PACKET:return 0;
        case VK_SHIFT:return ((param>>16)&0xff)==0x36?229:225;
    }
    uint32_t scan=uint32_t(param>>16)&0xff;bool ext=(param&(1LL<<24))!=0;
    // Tecla fabricada por programa (um teclado de tela), sem scancode.
    if(!scan){const UINT made=MapVirtualKeyW(UINT(key),MAPVK_VK_TO_VSC_EX);scan=made&0xff;ext=(made>>8)==0xe0;}
    if(!scan||scan>=0x80)return 0;
    if(ext)scan|=0x80;
    for(uint32_t i=4;i<sizeof(SET1);i++)if(SET1[i]==scan)return i;
    return 0;
}
extern "C" uint32_t vitrine_remote_usage(uint32_t key,int64_t param){return usage(key,LPARAM(param));}
static uint32_t mods() {
    uint32_t m=0;
    const int keys[8]={VK_LSHIFT,VK_RSHIFT,VK_LCONTROL,VK_RCONTROL,VK_LMENU,VK_RMENU,VK_LWIN,VK_RWIN};
    const uint32_t bits[8]={1,2,64,128,256,512,1024,2048};
    for(unsigned i=0;i<8;i++)if(GetKeyState(keys[i])&0x8000)m|=bits[i];
    if(GetKeyState(VK_CAPITAL)&1)m|=8192;if(GetKeyState(VK_NUMLOCK)&1)m|=4096;return m;
}
// O cursor do outro PC chega em RGBA, do tamanho que tem lá.
struct Shape { std::vector<uint8_t> rgba;int w=0,h=0,hot_x=0,hot_y=0; };
static HCURSOR make_cursor(const Shape& s,double ratio) {
    const int w=std::clamp(int(s.w*ratio+0.5),1,256),h=std::clamp(int(s.h*ratio+0.5),1,256);
    BITMAPV5HEADER head{};head.bV5Size=sizeof(head);head.bV5Width=w;head.bV5Height=-h;head.bV5Planes=1;head.bV5BitCount=32;head.bV5Compression=BI_BITFIELDS;
    head.bV5RedMask=0xff0000;head.bV5GreenMask=0xff00;head.bV5BlueMask=0xff;head.bV5AlphaMask=0xff000000;
    void* bits=nullptr;HDC screen=GetDC(nullptr);
    HBITMAP color=CreateDIBSection(screen,reinterpret_cast<BITMAPINFO*>(&head),DIB_RGB_COLORS,&bits,nullptr,0);ReleaseDC(nullptr,screen);
    if(!color||!bits){if(color)DeleteObject(color);return nullptr;}
    uint8_t* out=static_cast<uint8_t*>(bits);
    for(int y=0;y<h;y++)for(int x=0;x<w;x++) {
        // Média da área de origem, com a cor pesada pela transparência: a borda não escurece.
        const int x0=x*s.w/w,x1=std::max(x0+1,(x+1)*s.w/w),y0=y*s.h/h,y1=std::max(y0+1,(y+1)*s.h/h);
        uint32_t sum[4]{},count=0;
        for(int v=y0;v<y1&&v<s.h;v++)for(int u=x0;u<x1&&u<s.w;u++){const uint8_t* p=&s.rgba[(size_t(v)*s.w+u)*4];sum[0]+=p[0]*p[3];sum[1]+=p[1]*p[3];sum[2]+=p[2]*p[3];sum[3]+=p[3];count++;}
        uint8_t* q=out+(size_t(y)*w+x)*4;
        for(int c=0;c<3;c++)q[2-c]=sum[3]?uint8_t(sum[c]/sum[3]):0;
        q[3]=count?uint8_t(sum[3]/count):0;
    }
    HBITMAP mask=CreateBitmap(w,h,1,1,nullptr);
    ICONINFO info{FALSE,DWORD(std::clamp(int(s.hot_x*ratio+0.5),0,w-1)),DWORD(std::clamp(int(s.hot_y*ratio+0.5),0,h-1)),mask,color};
    HCURSOR made=static_cast<HCURSOR>(CreateIconIndirect(&info));DeleteObject(mask);DeleteObject(color);return made;
}
struct Window {
    HWND hwnd=nullptr;bool alive=true,visible=false,full=false,relative=false,hidden=false;RECT saved{},viewport{};
    std::unique_ptr<Renderer> renderer;std::wstring text;
    std::array<Input,512> input{};size_t used=0;uint32_t picture_w=0;
    Shape shape;HCURSOR cursor=nullptr;double cursor_ratio=0;
    void emit(Input e) { if(used==input.size()){used=1;input[0]={5,0,0,0,0};return;}input[used++]=e; }
    void relative_mode(bool on) {
        if(relative==on)return;relative=on;
        if(on){RECT r{};GetClientRect(hwnd,&r);MapWindowPoints(hwnd,nullptr,reinterpret_cast<POINT*>(&r),2);ClipCursor(&r);ShowCursor(FALSE);}
        else {ClipCursor(nullptr);ShowCursor(TRUE);}
    }
    // O cursor acompanha o tamanho da imagem: o de um PC em 4K não fica gigante numa tela menor.
    void fit_cursor(bool force) {
        if(shape.rgba.empty())return;
        const LONG drawn=viewport.right-viewport.left;
        const double ratio=picture_w&&drawn>0?double(drawn)/picture_w:1.0;
        if(!force&&std::abs(ratio-cursor_ratio)<0.01)return;
        cursor_ratio=ratio;
        if(HCURSOR next=make_cursor(shape,ratio)){HCURSOR old=cursor;cursor=next;show_cursor();if(old)DestroyIcon(old);}
    }
    HCURSOR current() const {return hidden?nullptr:cursor?cursor:LoadCursorW(nullptr,MAKEINTRESOURCEW(32512));}
    void show_cursor() const {
        POINT p{};RECT r{};GetClientRect(hwnd,&r);
        if(GetForegroundWindow()==hwnd&&GetCursorPos(&p)&&ScreenToClient(hwnd,&p)&&PtInRect(&r,p))SetCursor(current());
    }
    void cover() {
        MONITORINFO mi{sizeof(mi)};GetMonitorInfoW(MonitorFromWindow(hwnd,MONITOR_DEFAULTTONEAREST),&mi);
        SetWindowPos(hwnd,HWND_TOP,mi.rcMonitor.left,mi.rcMonitor.top,mi.rcMonitor.right-mi.rcMonitor.left,mi.rcMonitor.bottom-mi.rcMonitor.top,SWP_FRAMECHANGED);
    }
    void fullscreen() {
        full=!full;
        if(full){GetWindowRect(hwnd,&saved);SetWindowLongPtrW(hwnd,GWL_STYLE,WS_POPUP|WS_VISIBLE);cover();}
        else {SetWindowLongPtrW(hwnd,GWL_STYLE,WS_OVERLAPPEDWINDOW|WS_VISIBLE);SetWindowPos(hwnd,nullptr,saved.left,saved.top,saved.right-saved.left,saved.bottom-saved.top,SWP_NOZORDER|SWP_FRAMECHANGED);}
    }
    // Até a primeira imagem, a janela diz o que está acontecendo: sem isto, a espera pela
    // aprovação era uma tela sem nada (ou com o resto do que estava ali).
    void message(HDC dc,const RECT& r) const {
        FillRect(dc,&r,static_cast<HBRUSH>(GetStockObject(BLACK_BRUSH)));
        const int height=std::max<int>(16,(r.bottom-r.top)/34);
        HFONT font=CreateFontW(-height,0,0,0,FW_NORMAL,0,0,0,DEFAULT_CHARSET,0,0,CLEARTYPE_QUALITY,0,L"Segoe UI");HGDIOBJ old=SelectObject(dc,font);
        SetBkMode(dc,TRANSPARENT);SetTextColor(dc,RGB(235,235,235));
        const LONG margin=(r.right-r.left)/10;RECT size{0,0,r.right-r.left-margin*2,0};
        DrawTextW(dc,text.c_str(),-1,&size,DT_CENTER|DT_WORDBREAK|DT_CALCRECT|DT_NOPREFIX);
        RECT at{r.left+margin,(r.top+r.bottom-size.bottom)/2,r.right-margin,r.bottom};
        DrawTextW(dc,text.c_str(),-1,&at,DT_CENTER|DT_WORDBREAK|DT_NOPREFIX);
        SelectObject(dc,old);DeleteObject(font);
    }
    void paint() const {
        PAINTSTRUCT ps{};HDC dc=BeginPaint(hwnd,&ps);
        if(!renderer){RECT r{};GetClientRect(hwnd,&r);message(dc,r);}
        EndPaint(hwnd,&ps);
    }
    ~Window(){if(relative)relative_mode(false);renderer.reset();if(hwnd&&IsWindow(hwnd))DestroyWindow(hwnd);if(cursor)DestroyIcon(cursor);}
};
static LRESULT CALLBACK proc(HWND hwnd,UINT msg,WPARAM wp,LPARAM lp) {
    Window* w=reinterpret_cast<Window*>(GetWindowLongPtrW(hwnd,GWLP_USERDATA));
    if(msg==WM_NCCREATE){w=static_cast<Window*>(reinterpret_cast<CREATESTRUCTW*>(lp)->lpCreateParams);SetWindowLongPtrW(hwnd,GWLP_USERDATA,reinterpret_cast<LONG_PTR>(w));w->hwnd=hwnd;}
    if(!w)return DefWindowProcW(hwnd,msg,wp,lp);
    int x=GET_X_LPARAM(lp),y=GET_Y_LPARAM(lp);
    switch(msg) {
        case WM_CLOSE:w->alive=false;ShowWindow(hwnd,SW_HIDE);return 0;
        case WM_ERASEBKGND:return 1;
        case WM_PAINT:w->paint();return 0;
        case WM_SETCURSOR:if(LOWORD(lp)==HTCLIENT){SetCursor(w->current());return TRUE;}break;
        // Tela ligada, desligada ou de outro tamanho: a tela cheia volta a cobrir a tela inteira.
        case WM_DISPLAYCHANGE:if(w->full)w->cover();return 0;
        case WM_DPICHANGED:if(!w->full){const RECT* r=reinterpret_cast<const RECT*>(lp);SetWindowPos(hwnd,nullptr,r->left,r->top,r->right-r->left,r->bottom-r->top,SWP_NOZORDER|SWP_NOACTIVATE);}return 0;
        // Alt com uma letra é do outro PC. Aqui, o Windows apitava, e Alt+Espaço abria o menu da
        // janela e parava a sessão até ele fechar.
        case WM_CHAR:case WM_DEADCHAR:case WM_SYSCHAR:case WM_SYSDEADCHAR:return 0;
        case WM_SYSCOMMAND:{const WPARAM command=wp&0xfff0;if(command==SC_KEYMENU||command==SC_SCREENSAVE||command==SC_MONITORPOWER)return 0;break;}
        case WM_KILLFOCUS:w->emit({5,0,0,0,0});w->relative_mode(false);ReleaseCapture();return 0;
        case WM_KEYDOWN:case WM_KEYUP:case WM_SYSKEYDOWN:case WM_SYSKEYUP:{
            if(wp==VK_F4&&(GetKeyState(VK_MENU)&0x8000))return DefWindowProcW(hwnd,msg,wp,lp);
            const bool down=msg==WM_KEYDOWN||msg==WM_SYSKEYDOWN;
            // Segurado, o F repete: só o primeiro aperto troca a tela cheia.
            if(down && wp=='F' && (GetKeyState(VK_CONTROL)&0x8000) && (GetKeyState(VK_SHIFT)&0x8000)) {if(!(lp&(1LL<<30)))w->fullscreen();return 0;}
            const auto code=usage(wp,lp);if(!code)return 0;
            // Do Print Screen o Windows só entrega o soltar.
            if(wp==VK_SNAPSHOT&&!down)w->emit({1,int32_t(code),int32_t(mods()),1,0});
            w->emit({1,int32_t(code),int32_t(mods()),down?1:0,0});return 0;}
        case WM_MOUSEMOVE:if(!w->relative)w->emit({3,x,y,0,0});return 0;
        case WM_LBUTTONDOWN:case WM_LBUTTONUP:case WM_RBUTTONDOWN:case WM_RBUTTONUP:case WM_MBUTTONDOWN:case WM_MBUTTONUP:case WM_XBUTTONDOWN:case WM_XBUTTONUP:{
            const bool down=msg==WM_LBUTTONDOWN||msg==WM_RBUTTONDOWN||msg==WM_MBUTTONDOWN||msg==WM_XBUTTONDOWN;
            int b=(msg==WM_LBUTTONDOWN||msg==WM_LBUTTONUP)?1:(msg==WM_RBUTTONDOWN||msg==WM_RBUTTONUP)?3:(msg==WM_MBUTTONDOWN||msg==WM_MBUTTONUP)?2:GET_XBUTTON_WPARAM(wp)==XBUTTON1?4:5;
            if(down)SetCapture(hwnd);else if(!(wp&(MK_LBUTTON|MK_RBUTTON|MK_MBUTTON|MK_XBUTTON1|MK_XBUTTON2)))ReleaseCapture();
            // Com o jogo segurando o mouse, o cursor daqui não aparece e anda solto: em cima da
            // faixa preta da imagem, o clique (o tiro) era jogado fora.
            if(w->relative){x=(w->viewport.left+w->viewport.right)/2;y=(w->viewport.top+w->viewport.bottom)/2;}
            w->emit({2,b,down?1:0,x,y});return 0;}
        case WM_MOUSEWHEEL:w->emit({4,0,GET_WHEEL_DELTA_WPARAM(wp),0,0});return 0;
        case WM_MOUSEHWHEEL:w->emit({4,GET_WHEEL_DELTA_WPARAM(wp),0,0,0});return 0;
        case WM_INPUT:if(w->relative){UINT n=sizeof(RAWINPUT);RAWINPUT raw{};
            // Um aparelho que informa a posição (acesso remoto, caneta) não informa movimento.
            if(GetRawInputData(reinterpret_cast<HRAWINPUT>(lp),RID_INPUT,&raw,&n,sizeof(RAWINPUTHEADER))==n&&raw.header.dwType==RIM_TYPEMOUSE&&!(raw.data.mouse.usFlags&MOUSE_MOVE_ABSOLUTE)&&(raw.data.mouse.lLastX||raw.data.mouse.lLastY))w->emit({3,raw.data.mouse.lLastX,raw.data.mouse.lLastY,1,0});}break;
    }
    return DefWindowProcW(hwnd,msg,wp,lp);
}
// `x`,`y`: um ponto da tela do Tungsten. A janela nasce nela, em tela cheia: pelo sofá não há
// como arrastar nem aumentar uma janela pequena que abriu no monitor ao lado.
extern "C" int vitrine_remote_open(bool visible,int32_t x,int32_t y,void** output) {
    try {
        auto w=std::make_unique<Window>();w->visible=visible;
        WNDCLASSW wc{};wc.lpfnWndProc=proc;wc.hInstance=GetModuleHandleW(nullptr);wc.lpszClassName=L"VitrineLowlatClient";
        RegisterClassW(&wc);
        RECT area{0,0,1280,760};MONITORINFO mi{sizeof(mi)};
        if(GetMonitorInfoW(MonitorFromPoint(POINT{x,y},MONITOR_DEFAULTTOPRIMARY),&mi)) {
            const RECT& r=mi.rcWork;const LONG cw=(r.right-r.left)*2/3,ch=(r.bottom-r.top)*2/3;
            area={r.left+(r.right-r.left-cw)/2,r.top+(r.bottom-r.top-ch)/2,cw,ch};
        }
        if(!CreateWindowExW(0,wc.lpszClassName,L"Tungsten · Jogo remoto · Ctrl+Shift+F tela cheia · Alt+F4 desconecta",WS_OVERLAPPEDWINDOW,area.left,area.top,area.right,area.bottom,nullptr,nullptr,wc.hInstance,w.get()))return -1;
        if(visible){RAWINPUTDEVICE mouse{1,2,0,w->hwnd};RegisterRawInputDevices(&mouse,1,sizeof(mouse));w->fullscreen();ShowWindow(w->hwnd,SW_SHOW);SetForegroundWindow(w->hwnd);}
        *output=w.release();return 0;
    }catch(...){return -2;}
}
extern "C" void vitrine_remote_text(void* ptr,const wchar_t* text){auto& w=*static_cast<Window*>(ptr);w.text=text;if(!w.renderer)InvalidateRect(w.hwnd,nullptr,FALSE);}
extern "C" void vitrine_remote_cursor(void* ptr,const uint8_t* rgba,int32_t width,int32_t height,int32_t hot_x,int32_t hot_y,bool hidden) {
    auto& w=*static_cast<Window*>(ptr);
    try {
        if(rgba&&width>0&&height>0){w.shape.rgba.assign(rgba,rgba+size_t(width)*height*4);w.shape.w=width;w.shape.h=height;w.shape.hot_x=hot_x;w.shape.hot_y=hot_y;w.fit_cursor(true);}
    }catch(...){}
    if(w.hidden!=hidden){w.hidden=hidden;w.show_cursor();}
}
// Onde o cursor reaparece quando o jogo solta o mouse.
extern "C" void vitrine_remote_warp(void* ptr,int32_t x,int32_t y){auto& w=*static_cast<Window*>(ptr);POINT p{x,y};if(x>=0&&y>=0&&GetForegroundWindow()==w.hwnd&&ClientToScreen(w.hwnd,&p))SetCursorPos(p.x,p.y);}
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
        w.viewport=w.renderer->draw(w.hwnd,*p,true);w.picture_w=(p->rotation==1||p->rotation==3)?p->height:p->width;w.fit_cursor(false);return 0;
    }catch(HRESULT hr){return static_cast<int>(hr);}catch(...){return -1;}
}
extern "C" bool vitrine_remote_focused(void* ptr){auto& w=*static_cast<Window*>(ptr);return w.visible&&GetForegroundWindow()==w.hwnd;}
extern "C" void vitrine_remote_relative(void* ptr,bool on){auto& w=*static_cast<Window*>(ptr);w.relative_mode(on&&GetForegroundWindow()==w.hwnd);}
extern "C" void vitrine_remote_close(void* ptr){delete static_cast<Window*>(ptr);}

// O cursor feito a partir do que o outro PC mandou, lido de volta: tamanho, ponta e cor.
extern "C" int vitrine_remote_cursor_test() {
    Shape s;s.w=4;s.h=4;s.hot_x=2;s.hot_y=1;for(int i=0;i<16;i++){const uint8_t c[4]={200,100,50,255};s.rgba.insert(s.rgba.end(),c,c+4);}
    s.rgba[3]=0;
    HCURSOR made=make_cursor(s,2.0);if(!made)return 1;
    ICONINFO info{};if(!GetIconInfo(made,&info))return 2;
    BITMAP b{};GetObjectW(info.hbmColor,sizeof(b),&b);
    BITMAPINFO bi{};bi.bmiHeader={sizeof(BITMAPINFOHEADER),8,-8,1,32,BI_RGB};uint8_t px[256]{};
    HDC dc=GetDC(nullptr);const int got=GetDIBits(dc,info.hbmColor,0,8,px,&bi,DIB_RGB_COLORS);ReleaseDC(nullptr,dc);
    const bool ok=b.bmWidth==8&&b.bmHeight==8&&info.xHotspot==4&&info.yHotspot==2&&!info.fIcon&&got==8&&px[3]==0&&px[252]==50&&px[253]==100&&px[254]==200&&px[255]==255;
    DeleteObject(info.hbmColor);DeleteObject(info.hbmMask);DestroyIcon(made);return ok?0:3;
}
// A mensagem da espera, desenhada na memória (BGRA, de cima para baixo).
extern "C" int vitrine_remote_text_test(const wchar_t* text,int32_t width,int32_t height,uint8_t* out) {
    Window w;w.text=text;BITMAPINFO bi{};bi.bmiHeader={sizeof(BITMAPINFOHEADER),width,-height,1,32,BI_RGB};
    void* bits=nullptr;HDC dc=CreateCompatibleDC(nullptr);HBITMAP map=CreateDIBSection(dc,&bi,DIB_RGB_COLORS,&bits,nullptr,0);
    if(!map||!bits)return 1;
    HGDIOBJ old=SelectObject(dc,map);w.message(dc,RECT{0,0,width,height});GdiFlush();std::memcpy(out,bits,size_t(width)*height*4);
    SelectObject(dc,old);DeleteObject(map);DeleteDC(dc);return 0;
}
// A real hidden-window GPU gate: create two shared planes, use the same
// renderer and synchronization, then read the center pixel back.
extern "C" int vitrine_remote_render_test() {
    try {
        void* ptr=nullptr;if(vitrine_remote_open(false,0,0,&ptr)!=0)return 1;std::unique_ptr<Window>w(static_cast<Window*>(ptr));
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
