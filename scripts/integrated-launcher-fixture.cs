// Disposable owner-drawn launcher and game in one process, like SOTTR.
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Drawing;
class IntegratedLauncherFixture {
 delegate IntPtr Proc(IntPtr h,uint m,IntPtr w,IntPtr l);
 [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)] struct Class {
  public uint style;public Proc proc;public int clsExtra,wndExtra;public IntPtr instance,icon,cursor,background;public string menu,name;
 }
 [StructLayout(LayoutKind.Sequential)] struct Message {public IntPtr hwnd;public uint msg;public UIntPtr w;public IntPtr l;public uint time;public int x,y;public uint privateData;}
 [StructLayout(LayoutKind.Sequential)] struct Rect{public int l,t,r,b;}
 [DllImport("user32",CharSet=CharSet.Unicode)] static extern ushort RegisterClassW(ref Class c);
 [DllImport("user32",CharSet=CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex,string c,string title,uint style,int x,int y,int width,int height,IntPtr parent,IntPtr menu,IntPtr instance,IntPtr param);
 [DllImport("user32")] static extern IntPtr DefWindowProcW(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32")] static extern int GetMessageW(out Message m,IntPtr h,uint min,uint max);
 [DllImport("user32")] static extern bool TranslateMessage(ref Message m);
 [DllImport("user32")] static extern IntPtr DispatchMessageW(ref Message m);
 [DllImport("user32")] static extern bool ShowWindow(IntPtr h,int mode);
 [DllImport("user32")] static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32")] static extern void PostQuitMessage(int code);
 [DllImport("user32")] static extern bool DestroyWindow(IntPtr h);
 [DllImport("user32")] static extern bool ValidateRect(IntPtr h,IntPtr r);
 [DllImport("user32",CharSet=CharSet.Unicode)] static extern int MessageBoxW(IntPtr h,string message,string title,uint type);
 static Proc callback=Window;static IntPtr launcher,game;static string log;
 static void Record(string s){File.AppendAllText(log,s+"\n");}
 static void StartGame(){game=CreateWindowExW(0,"cdcSystemWindowClass","Vitrine Same PID Game",0x90C80000,220,180,1000,640,IntPtr.Zero,IntPtr.Zero,IntPtr.Zero,IntPtr.Zero);ShowWindow(launcher,0);SetForegroundWindow(game);Record("game:"+game.ToInt64());}
 static IntPtr Window(IntPtr h,uint m,IntPtr w,IntPtr l){
  if(m==15){using(var g=Graphics.FromHwnd(h)){
   g.Clear(Color.FromArgb(18,24,35));using(var font=new Font("Segoe UI",20)){
    g.DrawString(h==game?"Jogo de teste — mesmo PID":"Launcher de teste — sem UIA",font,Brushes.White,28,25);
    if(h!=game){g.DrawString("Play",font,Brushes.White,28,180);g.DrawString("Options",font,Brushes.White,28,245);g.DrawString("Quit",font,Brushes.White,28,345);}
   }}ValidateRect(h,IntPtr.Zero);return IntPtr.Zero;}
  if(m==0x202&&h==launcher){int y=(int)((l.ToInt64()>>16)&65535);Record("click:"+y);
   if(y>=180&&y<235){StartGame();}
   else if(y>=245&&y<305){Record("options");MessageBoxW(launcher,"Configuração de teste. Nenhum ajuste do computador é alterado.","Vitrine Launcher Options",0);Record("options-closed");}
   else if(y>=345){DestroyWindow(launcher);PostQuitMessage(0);}return IntPtr.Zero;
  }
  if(m==0x10){if(h==launcher&&Environment.GetEnvironmentVariable("VITRINE_FIXTURE_CLOSE_HANDOFF")=="1"){StartGame();return IntPtr.Zero;}DestroyWindow(h);PostQuitMessage(0);return IntPtr.Zero;}
  return DefWindowProcW(h,m,w,l);
 }
 [STAThread] static void Main(){
  log=Environment.GetEnvironmentVariable("VITRINE_FIXTURE_LOG");
  foreach(string name in new[]{"TR11NxApp","cdcSystemWindowClass"}){var c=new Class{name=name,proc=callback};if(RegisterClassW(ref c)==0)throw new Exception("RegisterClass");}
  launcher=CreateWindowExW(0,"TR11NxApp","Vitrine Integrated Launcher",0x90800000,400,300,790,444,IntPtr.Zero,IntPtr.Zero,IntPtr.Zero,IntPtr.Zero);
  if(launcher==IntPtr.Zero)throw new Exception("CreateWindow");ShowWindow(launcher,5);SetForegroundWindow(launcher);Record("launcher:"+launcher.ToInt64());
  Message message;while(GetMessageW(out message,IntPtr.Zero,0,0)>0){TranslateMessage(ref message);DispatchMessageW(ref message);}
 }
}
