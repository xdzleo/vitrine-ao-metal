# Instalação do Matrix

Execute `Vitrine-1.7.0-Setup.exe` e aceite a solicitação do Windows. O destino
padrão é `C:\Program Files\Vitrine`, para todos os usuários do computador.
O instalador inclui o Visual C++ x64 oficial da Microsoft e o instala apenas
se a versão necessária ainda não estiver disponível. Não é preciso baixar
DLLs ou extrair um ZIP. Requisitos: Windows 10 2004/11 x64, CPU com suporte
x86-64-v3/AVX2 e GPU/driver DirectX 12.

## Organização

- `vitrine_shell.exe`: entrada dos atalhos, supervisor e recuperação; sem terminal.
- `vitrine.exe`: dashboard, sem janela de terminal na versão de produção.
- `steam_achievements.exe`: auxiliar interno, iniciado sem janela de console.
- `dstorage.dll` e `dstoragecore.dll`: runtime do DirectStorage.
- `assets/console`: artes BC7 utilizadas pela interface.
- `docs`: guia e notas da versão.
- `licenses`: licenças e origem dos recursos de terceiros.
- `BUILD.json`: versão, commit e hashes dos arquivos instalados.

O menu Iniciar recebe Matrix, Recuperação do Matrix e o guia; o atalho na área de trabalho é opcional.
O instalador registra `HKLM\Software\Vitrine`, o App Paths de `vitrine.exe` e
`HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\Vitrine.Dashboard_is1`.
O App Paths e os atalhos apontam ao supervisor, que abre o dashboard por caminho absoluto.
O aplicativo aparece em Configurações → Aplicativos → Aplicativos instalados.

## Atualizar e remover

Execute o Setup da próxima versão: o identificador de instalação permanece
o mesmo e os arquivos do aplicativo são atualizados no destino existente.
Encerre o jogo antes de atualizar a dashboard. O instalador usa o mecanismo
do Windows para detectar arquivos do Matrix em uso, sem encerrar jogos por nome.

Desinstale por Aplicativos instalados. Só os arquivos registrados na instalação
são removidos. Configurações, contas e caches ficam em `%LOCALAPPDATA%\Vitrine`;
downloads, jogos, saves e dados de outras aplicações não são apagados.
Os runtimes compartilhados Microsoft Visual C++ e GameInput também são preservados.

## Distribuição e suporte

O Setup é um único arquivo e funciona sem acesso à internet para instalar
seus componentes. Entrar nas contas, carregar conteúdo remoto e baixar jogos
exige conexão. Esta versão não possui assinatura Authenticode própria.

Para instalação administrada:

```powershell
.\Vitrine-1.7.0-Setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LOG="C:\Temp\vitrine-setup.log"
```

Build: `cargo build --release --bins`, seguido de
`python scripts/build-installer.py --iscc CAMINHO\ISCC.exe --vc-redist CAMINHO\VC_redist.x64.exe --gameinput-redist CAMINHO\GameInputRedist.msi`.
O script exige árvore limpa e verifica assinatura Microsoft, versão do binário,
subsistema gráfico e hashes das artes. Inno Setup 7 é necessário.
`--smoke-test --allow-dirty` produz uma identidade de teste separada, usada
por `scripts/installer-smoke.py`, sem alterar o registro do Matrix de verdade.
