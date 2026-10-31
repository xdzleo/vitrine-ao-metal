; Um repack de mentira, para testar o caminho inteiro sem baixar jogo nenhum.
; O comportamento é o que importa e é o de um FitGirl/DODI: um Inno Setup real
; que primeiro dá uma olhada rápida em cada .bin (como uma verificação) e depois
; lê um por vez, em ordem, sem voltar atrás. Se um .bin ainda necessário tiver
; sumido, abrir o arquivo levanta exceção e a instalação falha — é o que prova
; que a Vitrine não apagou cedo demais.
;
; /DFALHAR gera a variante que quebra ao chegar na terceira parte.
; Compilado por scripts/repack-smoke.py.

#ifndef OutDir
  #error OutDir is required
#endif
#ifndef PayloadDir
  #error PayloadDir is required
#endif

[Setup]
AppName=Repack de Teste da Vitrine
AppVersion=1.0
AppId=VitrineRepackFixture
DefaultDirName={autopf}\VitrineRepackFixture
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
Compression=none
OutputDir={#OutDir}
#ifdef FALHAR
OutputBaseFilename=setup-falha
#else
OutputBaseFilename=setup
#endif

[Files]
Source: "{#PayloadDir}\Jogo.exe"; DestDir: "{app}"
Source: "{#PayloadDir}\Config.exe"; DestDir: "{app}\Ferramentas"
Source: "{#PayloadDir}\vcredist_x64.exe"; DestDir: "{app}\_CommonRedist"

[Code]
const
  PARTES = 4;
  OLHADA_MS = 300;
  LEITURA_MS = 12000;

function Parte(i: Integer): String;
begin
  Result := ExpandConstant('{src}\fg-0') + IntToStr(i) + '.bin';
end;

procedure Segurar(i, ms: Integer);
var
  F: TFileStream;
begin
  F := TFileStream.Create(Parte(i), fmOpenRead or fmShareDenyNone);
  try
    Sleep(ms);
  finally
    F.Free;
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  i: Integer;
begin
  if CurStep <> ssInstall then
    Exit;
  for i := 1 to PARTES do
    Segurar(i, OLHADA_MS);
  for i := 1 to PARTES do
  begin
#ifdef FALHAR
    if i = 3 then
      RaiseException('falha de teste na parte 3');
#endif
    Segurar(i, LEITURA_MS);
  end;
end;
