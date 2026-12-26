; Build with scripts/build-installer.py. Only the explicit staged payload is shipped.
#ifndef AppVersion
  #error AppVersion is required
#endif
#ifndef PayloadDir
  #error PayloadDir is required
#endif
#ifndef OutputDir
  #error OutputDir is required
#endif
#ifdef SmokeTest
  #define AppName "Vitrine Installer Test"
  #define InstallDirName "Vitrine Installer Test"
  #define ProductKey "VitrineInstallerTest"
  #define ProductId "Vitrine.InstallerTest"
  #define AppPathName "vitrine-installer-test.exe"
  #define OutputName "Vitrine-Installer-Test-Setup"
#else
  ; O nome na tela é Matrix. A pasta, o AppId e a chave do registro continuam os de
  ; antes: é isso que faz o Setup novo atualizar a instalação existente no lugar.
  #define AppName "Matrix"
  #define InstallDirName "Vitrine"
  #define ProductKey "Vitrine"
  #define ProductId "Vitrine.Dashboard"
  #define AppPathName "vitrine.exe"
  #define OutputName "Vitrine-" + AppVersion + "-Setup"
#endif

[Setup]
AppId={#ProductId}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Matrix
AppPublisherURL=https://github.com/xdzleo/vitrine-ao-metal
AppSupportURL=https://github.com/xdzleo/vitrine-ao-metal/issues
AppUpdatesURL=https://github.com/xdzleo/vitrine-ao-metal/releases
VersionInfoVersion={#AppVersion}.0
VersionInfoDescription=Instalador do Matrix
DefaultDirName={autopf}\{#InstallDirName}
DefaultGroupName={#AppName}
; O grupo antigo ("Vitrine" ou "Tungsten") não é reaproveitado: os atalhos novos se chamam Matrix.
UsePreviousGroup=no
DisableProgramGroupPage=yes
UsePreviousAppDir=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
SetupArchitecture=x64
MinVersion=10.0.19041
OutputDir={#OutputDir}
OutputBaseFilename={#OutputName}
SetupIconFile=..\assets\console\app.ico
UninstallDisplayIcon={app}\vitrine.exe
UninstallDisplayName={#AppName}
WizardStyle=modern dark polar
WizardSizePercent=110
DisableWelcomePage=no
Compression=lzma2/ultra64
SolidCompression=yes
CloseApplications=yes
CloseApplicationsFilter=vitrine_shell.exe,vitrine.exe,steam_achievements.exe,ui_bridge.exe,vitrine_sensor.exe,vitrine_toast.exe,trophynx_host.exe,matrix_celular.exe,matrix_retomar_host.exe
RestartApplications=no
ChangesAssociations=yes

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Messages]
WelcomeLabel2=Seu painel de jogos, pronto para a sala.%n%nO Matrix será instalado com os componentes necessários, atalhos e desinstalador.%n%nContas, preferências, capas e jogos permanecem no perfil de cada usuário.
FinishedLabel=O Matrix foi instalado no seu computador.%n%nAbra pelo menu Iniciar ou pelo atalho da área de trabalho. Use o controle para navegar.

[Tasks]
Name: "desktopicon"; Description: "Criar atalho na área de trabalho"; GroupDescription: "Atalhos:";

[Files]
Source: "{#VcRedist}"; Flags: dontcopy
Source: "{#GameInputRedist}"; Flags: dontcopy
Source: "{#PayloadDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[InstallDelete]
; Os atalhos com os nomes antigos do app. Sem isto, quem atualiza ficaria com dois.
Type: filesandordirs; Name: "{commonprograms}\Vitrine"
Type: files; Name: "{commondesktop}\Vitrine.lnk"
Type: files; Name: "{userdesktop}\Vitrine.lnk"
Type: filesandordirs; Name: "{commonprograms}\Tungsten"
Type: files; Name: "{commondesktop}\Tungsten.lnk"
Type: files; Name: "{userdesktop}\Tungsten.lnk"

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\vitrine_shell.exe"; WorkingDir: "{app}"; AppUserModelID: "{#ProductId}"
Name: "{group}\Recuperação do Matrix"; Filename: "{app}\vitrine_shell.exe"; Parameters: "--recovery"; WorkingDir: "{app}"
Name: "{group}\Guia do Matrix"; Filename: "{app}\docs\GUIA.html"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\vitrine_shell.exe"; WorkingDir: "{app}"; Tasks: desktopicon; AppUserModelID: "{#ProductId}"

[Registry]
Root: HKLM; Subkey: "Software\{#ProductKey}"; Flags: uninsdeletekeyifempty
Root: HKLM; Subkey: "Software\{#ProductKey}"; ValueType: string; ValueName: "InstallLocation"; ValueData: "{app}"; Flags: uninsdeletevalue
Root: HKLM; Subkey: "Software\{#ProductKey}"; ValueType: string; ValueName: "Version"; ValueData: "{#AppVersion}"; Flags: uninsdeletevalue
Root: HKLM; Subkey: "Software\{#ProductKey}"; ValueType: string; ValueName: "Publisher"; ValueData: "Matrix"; Flags: uninsdeletevalue
Root: HKLM; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#AppPathName}"; Flags: uninsdeletekeyifempty
Root: HKLM; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#AppPathName}"; ValueType: string; ValueName: ""; ValueData: "{app}\vitrine_shell.exe"; Flags: uninsdeletevalue
Root: HKLM; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#AppPathName}"; ValueType: string; ValueName: "Path"; ValueData: "{app}"; Flags: uninsdeletevalue

[UninstallRun]
; EasyFPS: tira a tarefa agendada elevada e a copia do ajudante em {app}\EasyFPS.
Filename: "{app}\vitrine_shell.exe"; Parameters: "--remover-elevacao"; Flags: runhidden waituntilterminated skipifdoesntexist; RunOnceId: "Elevacao"
Filename: "{app}\vitrine_sensor.exe"; Parameters: "--desinstalar"; Flags: runhidden waituntilterminated skipifdoesntexist; RunOnceId: "EasyFPS"
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""Tungsten (celular)"""; Flags: runhidden waituntilterminated; RunOnceId: "FirewallCelular"

[Run]
; O celular na rede de casa (ver src/celular.rs): a porta 8370, só para a sub-rede local.
; Apaga antes de criar, para a reinstalação não empilhar regras iguais. A regra guarda o nome
; antigo do app: é por ele que esta e as versões instaladas a acham para apagar.
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""Tungsten (celular)"""; Flags: runhidden waituntilterminated
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""Tungsten (celular)"" dir=in action=allow protocol=TCP localport=8370 remoteip=localsubnet profile=any"; Flags: runhidden waituntilterminated; StatusMsg: "Liberando o Matrix para o celular na rede de casa..."
; A Vitrine sempre como administrador, sem aviso: o instalador (já elevado)
; registra a tarefa "Vitrine\Abrir". Ver src/elevacao.rs.
Filename: "{app}\vitrine_shell.exe"; Parameters: "--registrar-elevacao"; Flags: runhidden waituntilterminated; StatusMsg: "Preparando o Matrix para abrir como administrador..."
Filename: "{app}\vitrine_shell.exe"; Description: "Abrir o Matrix"; WorkingDir: "{app}"; Flags: nowait postinstall skipifsilent runasoriginaluser

[Code]
var RuntimeRestart: Boolean;

function IsProcessorFeaturePresent(Feature: Cardinal): Boolean;
  external 'IsProcessorFeaturePresent@kernel32.dll stdcall';

function InitializeSetup: Boolean;
var Previous: String; Have, Offered: Int64;
begin
  Result := IsProcessorFeaturePresent(40); { PF_AVX2_INSTRUCTIONS_AVAILABLE }
  if not Result then begin
    SuppressibleMsgBox('Esta versão do Matrix requer um processador x64 com AVX2.', mbError, MB_OK, IDOK);
    exit;
  end;
  if RegQueryStringValue(HKLM64, 'Software\{#ProductKey}', 'Version', Previous) then
    if StrToVersion(Previous, Have) and StrToVersion('{#AppVersion}', Offered) then
      if ComparePackedVersion(Have, Offered) > 0 then begin
        Result := False;
        SuppressibleMsgBox('Uma versão mais recente do Matrix já está instalada.', mbError, MB_OK, IDOK);
      end;
end;

function RuntimeReady: Boolean;
var InstalledVersion: String; Have, Need: Int64;
begin
  Result := GetVersionNumbersString(ExpandConstant('{sys}\vcruntime140.dll'), InstalledVersion);
  if Result then
    Result := StrToVersion(InstalledVersion, Have) and StrToVersion('{#VcVersion}', Need);
  if Result then Result := ComparePackedVersion(Have, Need) >= 0;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var ExitCode: Integer;
begin
  Result := '';
  if RuntimeReady then
    Log('Microsoft Visual C++ x64: prerequisite already satisfied.');
  if not RuntimeReady then begin
    ExtractTemporaryFile('VC_redist.x64.exe');
    if not Exec(ExpandConstant('{tmp}\VC_redist.x64.exe'), '/install /quiet /norestart', '', SW_HIDE, ewWaitUntilTerminated, ExitCode) then
      Result := 'Não foi possível iniciar a instalação do componente Microsoft Visual C++. Tente novamente.'
    else if (ExitCode = 3010) then RuntimeRestart := True
    else if (ExitCode <> 0) and (ExitCode <> 1638) then
      Result := Format('O componente Microsoft Visual C++ não pôde ser instalado (código %d).', [ExitCode]);
  end;
  if (Result = '') and not RuntimeRestart and not RuntimeReady then
    Result := 'O componente Microsoft Visual C++ ainda não está disponível. Reinicie o Windows e execute o instalador novamente.';
  if Result <> '' then exit;
  { Microsoft's redistributable checks versions and never downgrades a newer runtime. }
  ExtractTemporaryFile('GameInputRedist.msi');
  if not Exec(ExpandConstant('{sys}\msiexec.exe'), '/i "' + ExpandConstant('{tmp}\GameInputRedist.msi') + '" /qn /norestart', '', SW_HIDE, ewWaitUntilTerminated, ExitCode) then
    Result := 'Não foi possível iniciar a instalação do Microsoft GameInput.'
  else if ExitCode = 3010 then RuntimeRestart := True
  else if (ExitCode <> 0) and (ExitCode <> 1638) then
    Result := Format('O Microsoft GameInput não pôde ser instalado (código %d).', [ExitCode]);
end;

function NeedRestart: Boolean;
begin
  Result := RuntimeRestart;
end;

function InitializeUninstall: Boolean;
var Code: Integer;
begin
  { Verify before Inno stops/removes any file. The helper only reads policies. }
  Result := Exec(ExpandConstant('{app}\vitrine_shell.exe'), '--uninstall-check', '', SW_HIDE, ewWaitUntilTerminated, Code);
  if Result then Result := Code = 0;
  if not Result then
    SuppressibleMsgBox('A remoção foi interrompida para preservar a interface de login. Em Sistema > Inicialização, restaure o desktop em todas as contas configuradas como console.', mbError, MB_OK, IDOK);
end;
