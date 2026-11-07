# Vitrine 1.10.0 — Abre na metade do tempo, EasyFPS, FitGirl sem setup e Discord

A Vitrine abre em menos da metade do tempo e passa a abrir sempre como administrador, sem
nenhum aviso do Windows depois da instalação. Repacks da FitGirl instalam pelo mesmo caminho
direto da DODI, sem o dobro de espaço e sem nunca instalar Visual C++, DirectX ou .NET. O
EasyFPS mostra FPS e temperaturas por cima do jogo, launchers de qualquer jogo são
reconhecidos sozinhos, e a tela de amigos ganhou o Discord.

> **Instale pelo Setup.** Esta versão muda o supervisor (a abertura como administrador), então
> a atualização pelo menu de uma 1.9.x pede o Setup desta vez. O Windows pede administrador
> uma vez, na instalação — é a última.

**Abertura em menos da metade do tempo**

- Da execução ao primeiro quadro: de ~465 ms para ~220–230 ms, medido na máquina de
  referência (RTX 5090). A primeira abertura depois de atualizar leva ~400 ms, porque refaz o
  cache das fontes.
- O atlas de fontes fica pronto no disco (`atlas.bin`) e é relido em ~6 ms; ele se refaz
  sozinho se mudar o executável, uma fonte instalada ou a suavização do Windows.
- O dispositivo gráfico, a fila de comandos, o DirectStorage e o som nascem em paralelo, e o
  primeiro `Present` (~33 ms fixos do Windows) é pago ao lado.
- Cada abertura grava a linha do tempo em `%LOCALAPPDATA%\Vitrine\abertura.txt`.

**Sempre como administrador, sem aviso**

- O instalador registra a tarefa agendada `Vitrine\Abrir`; aberta pelo atalho ou no login, a
  Vitrine se reabre elevada por ela, sem aviso. Desempacotar repacks e o EasyFPS não pedem
  mais nada.
- A Steam, o navegador e o cliente de torrent continuam abrindo **sem** administrador: os
  endereços (`steam://`, links, magnets) vão pelo Explorer da área de trabalho.
- Elevada, a atualização pelo menu guarda as versões dentro de `Program Files\Vitrine`, onde
  só o administrador altera.

**FitGirl pelo caminho direto, como a DODI**

- Os `fg-NN.bin` (e os `fg-selective-*.bin` escolhidos) são desempacotados direto, sem rodar
  o setup. Os `fg-optional-*.bin` (bônus) ficam de fora.
- Sem o dobro de espaço: o trecho já lido de cada `.bin` volta ao disco enquanto desempacota,
  e cada parte some ao terminar. Medido no 9 Monkeys of Shaolin: 6,7 GB instalados com só
  ~430 MB além do tamanho final no pior momento, em ~70 s.
- Visual C++, DirectX, .NET e a verificação de arquivos do repack nunca rodam.
- **Corrigido:** "unsupported compression method" e travamento com a caixa "Can't open read
  file mapping!". O desempacotador passa o `arc.ini` ao `unarc` e acerta a conversa com as
  pontes CLS antigas (`srep`, `lolz`); os descompactadores fecham junto com ele.
- Erro de desempacotamento agora diz a causa real do `unarc`, e não "código -1".

**EasyFPS**

- Em Desempenho do jogo (menu rápido, com o jogo aberto): A liga e desliga.
- No canto do jogo: FPS (verde, amarelo, vermelho), 1% low, tempo de quadro, temperatura e
  uso da GPU e da CPU.
- FPS pelos eventos do Windows, como o PresentMon: nada é injetado no jogo. GPU pelo driver da
  NVIDIA; temperatura do Ryzen pelo driver PawnIO, instalado na primeira vez.

**Launchers de qualquer jogo**

- Launcher, depois o jogo, depois outro launcher: cada um é reconhecido pela forma da janela
  (WinForms, MFC, diálogo, WPF, Qt), sem perfil por jogo, e vai para o controle em modo mouse
  com LB+RB para fechar.
- O prazo para o jogo abrir pausa enquanto o launcher espera; um jogo que volta ao launcher
  ao sair mantém a sessão.
- Batman: Arkham Asylum/City GOTY (`BmLauncher.exe`) com perfil próprio.

**Discord na tela de amigos**

- Entrar pelo QR code, como no app do PC (a senha nunca passa pela Vitrine; o acesso fica
  guardado só para este usuário do Windows).
- Conversas, grupos e servidores em tempo real; ler e enviar mensagens pelo controle.

**Notificação de conquista**

- Configurações › Notificações: estilos nativos e estilos "Rune" (metal líquido, neon,
  faíscas), com "Testar notificação".
- **Corrigido:** a notificação e o EasyFPS derrubavam a Vitrine no meio do jogo neste Windows
  (build 26300); agora desenham numa janela em camadas.

**Também**

- O catálogo não reconfere milhares de arquivos a cada volta da busca de fichas.
- A atualização pelo menu aceita os ajudantes `torrent_host.exe`, `vitrine_sensor.exe` e
  `vitrine_toast.exe` (antes, um pacote com o `torrent_host.exe` era recusado).

**Limites conhecidos**

- Conta sem administrador do Windows não abre elevada; segue como antes.
- Um programa rodando na sua conta também consegue abrir a Vitrine elevada sem aviso — o
  preço de nunca pedir confirmação.
- Jogos Vulkan/OpenGL em tela cheia exclusiva podem aparecer como "sem quadros" no EasyFPS.
- Um jogo feito em WPF ou Qt rodando em janela seria tratado como launcher.
