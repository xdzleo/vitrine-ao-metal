"""O sinal do monitor principal: cada falta de mais de 40 ms no retraço vertical, com a hora.

Uso: python scripts/sinal_do_monitor.py [segundos]. Só observa. As fotos da tela não mostram o
monitor apagando na troca de modo; isto mostra. Processo à parte: dentro do teste, as travadas
do próprio teste pareciam faltas do monitor.
"""
import ctypes as C, ctypes.wintypes as W, time, sys
G=C.WinDLL('gdi32')
class A(C.Structure): _fields_=[('n',W.WCHAR*32),('a',W.UINT),('l',W.DWORD*2),('f',W.UINT)]
class R(C.Structure): _fields_=[('a',W.UINT),('d',W.UINT),('f',W.UINT)]
def ab():
    a=A(n='\\\\.\\DISPLAY1'); return a if G.D3DKMTOpenAdapterFromGdiDisplayName(C.byref(a))==0 else None
fim=time.time()+float(sys.argv[1]); h=lambda t: time.strftime('%H:%M:%S',time.localtime(t))+'.%03d'%(t%1*1000)
K=C.WinDLL('kernel32'); K.GetCurrentThread.restype=W.HANDLE; K.SetThreadPriority.argtypes=[W.HANDLE,C.c_int]; K.SetThreadPriority(K.GetCurrentThread(),15)
a=ab(); ant=time.time(); n=0; err=0
while time.time()<fim:
    st=G.D3DKMTWaitForVerticalBlankEvent(C.byref(R(a.a,0,a.f))) if a else 1
    t=time.time()
    if st: err+=1; time.sleep(.004); a=ab(); continue
    n+=1
    if t-ant>.04: print(h(ant),'SEM SINAL',round((t-ant)*1000),'ms erros',err,flush=True); err=0
    ant=t
print('retracos',n)
