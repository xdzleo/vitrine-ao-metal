# Tungsten 1.19.17 — nenhum instalador na tela, o runtime que faltar, e o som em todas as telas

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**Novidade: nenhum instalador aparece na tela, e todos mostram a porcentagem**

- Todo instalador roda escondido, numa área de trabalho invisível, sem ninguém clicar em nada:
  - **com o modo silencioso de cada um**: Inno Setup, NSIS, MSI, InstallShield, Advanced
    Installer, WiX (Burn), Wise, Setup Factory, InstallAware, InstallBuilder, install4j,
    Clickteam, Squirrel (o do Mudlet) e Velopack (o do osu!);
  - **autoextraíveis** (7-Zip, WinRAR, IExpress): os arquivos saem, e o que vier dentro é
    instalado: um jogo pronto vira o jogo, outro instalador roda do mesmo jeito. O WinRAR que
    roda um setup no fim (`Setup=`) é tratado como instalador: os arquivos dele vão para uma
    pasta que some no fim, e o setup de dentro recebe a pasta da biblioteca;
  - **imagem de disco** (`.iso`): montada, instalada de dentro (ou copiada, se o jogo vier
    pronto) e desmontada;
  - **qualquer outro instalador**: o Tungsten responde o assistente sozinho. Aceita a licença,
    põe a pasta da biblioteca, desmarca "abrir o jogo" e "ler o leia-me", recusa as ofertas de
    outros programas e nunca aperta Cancelar, Voltar nem Reiniciar. Lê vários idiomas,
    inclusive o russo dos repacks. Na página que só mostra a pasta, sem campo para escrever (a
    do InstallShield), ele aperta "Procurar" uma vez e escreve a pasta na janela de escolher.
- **A porcentagem em todos**: a barra do próprio instalador, lida da janela escondida. Sem barra
  (o NSIS silencioso não mostra nenhuma), conta quanto ele já leu do pacote, numa régua medida
  para cada tipo (o install4j e o Squirrel leem o pacote de 4 a 7 vezes até acabar; o Velopack
  conta pelo que grava). No MSI entra também o que o serviço do Windows Installer leu. Enquanto
  um assistente está perguntando, a conta espera a barra da instalação de verdade, e a
  porcentagem não sobe para 99% antes da hora. Downloads mostra o que a janela escondida está
  dizendo e se o assistente está sendo respondido pelo Tungsten.
- **E em todo o resto também**: o instalador aberto na tela (o A, depois de um número de série)
  tem a barra dele lida, sem clique nenhum, inclusive a do processo que ele abre (o `setup.tmp`
  do Inno); o jogo tirado do pacote sem o instalador conta quanto do pacote já foi lido; e os
  runtimes mostram o download, depois a porcentagem do próprio instalador (a do DISM, no .NET
  3.5), com "1 de 3" quando são vários. A linha nunca fica sem número enquanto instala: começa
  em 0%, e não em "Esperando a vez". "Na fila" aparece só quando é isso mesmo, esperando o
  instalador de outro jogo terminar (um de cada vez). E o que terminou mostra 100%.
- **O que não dá para responder** (número de série, senha, uma tela desconhecida): o Tungsten
  para e avisa. O A no jogo abre o instalador na tela, como um duplo clique.
- **Pedido de reinício no fim**: recusado. O jogo fica instalado, e o reinício fica para quando
  você quiser.
- O que não faz: de um disco com pasta de crack, só instala o que o próprio disco instala; a
  pasta não é copiada.
- Limites conhecidos:
  - a caixa "abrir o jogo" no fim de alguns Inno vem numa lista que não aceita clique de fora. O
    jogo abre escondido e é fechado em seguida;
  - Wise e Setup Factory calados instalam na pasta que o próprio instalador escolhe (o Half-Life:
    Uplink vai para `C:\Sierra`), e o Squirrel sempre na pasta do usuário. O WiX Burn recebe a
    pasta, mas só a usa quando o pacote deixa (o do Moonlight, feito no Burn 7, não deixa). O
    Tungsten acha o jogo onde ele ficou;
  - o motor do InstallShield pode levar uns 30 s para sair depois do "Concluir"; até lá
    Downloads mostra a tela final dele;
  - telas que não são do Windows (desenhadas pelo próprio instalador) o Tungsten não lê. Quase
    todo instalador assim tem modo silencioso, que é o que roda; o que não tiver vai para o A.

**Novidade: o runtime que o jogo pede, e só o que faltar**

- Antes, o Visual C++ e o DirectX que vêm com o jogo eram fechados, "porque o Windows já tem". Nem
  sempre tem: num Windows 11 de quem joga muito faltavam o Visual C++ 2010 e o 2013, o XNA, o
  OpenAL, o PhysX antigo e o .NET 3.5. O jogo instalava e não abria.
- Agora, com o jogo no disco, o Tungsten lê o que os executáveis dele pedem (o principal e os
  outros da pasta, como o de dentro de `Binaries\Win64` nos jogos da Unreal, mais as DLLs do
  próprio jogo que eles carregam) e procura cada um onde o Windows procuraria. **Só o que falta**
  é instalado, calado, numa área de trabalho escondida: primeiro o instalador que veio com o jogo
  ou com o repack, senão o oficial, baixado de quem o publica. O que o PC já tem nunca roda de
  novo, e os redistribuíveis que o instalador do jogo dispara continuam fechados.
- Visual C++ de 2005 a 2022 (32 e 64 bits), o DirectX de junho de 2010 (D3DX, XInput 1.3,
  XAudio 2.7), XNA 3.1 e 4.0, .NET 3.5 (ligado pelo próprio Windows), OpenAL e PhysX antigo.
- **Nada roda sem a assinatura digital válida** de quem publica (Microsoft, NVIDIA no PhysX,
  Creative no OpenAL). Um arquivo alterado é recusado, mesmo com o nome certo dentro.
- Downloads mostra o passo ("baixando o Visual C++ 2013 (32 bits), que o jogo pede", com a
  porcentagem), e o fim diz o que foi instalado.

**Novidade: o que fazer quando o instalador não instala**

- **O caminho direto não abriu o repack** (um setup novo demais para o desempacotador, um método
  de compressão que ele não tem): antes era erro; agora, se nenhuma parte foi gasta, quem tenta é
  o instalador do próprio repack. Os componentes opcionais só saem depois que o caminho direto
  mostra que abre o pacote.
- **O instalador terminou sem instalar e nada do repack foi gasto**: o jogo é tirado do pacote
  sem ele, quando o pacote se abre por fora (Inno até a 6.1, e MSI pela instalação
  administrativa do próprio Windows). O que sai precisa ter ao menos metade do tamanho do pacote:
  a casca de um repack não passa por jogo. Instalador que pede número de série ou senha não é
  contornado.
- **Instalador de 16 bits** (Windows 3.1 ou DOS, que o Windows de 64 bits não roda): o Tungsten
  procura outro instalador no mesmo disco (`SETUP32.EXE`, a pasta `WIN32`) e instala por ele, sem
  a janela de erro do Windows. Sem outro, diz por quê.
- **O Windows não abriu o instalador**: o motivo vem dito (o antivírus bloqueou, o Controle
  Inteligente de Aplicativos bloqueou, o arquivo sumiu), no lugar de "permissão recusada?". O
  Tungsten não contorna bloqueio do antivírus nem do Windows.
- **Repack retomado pelo caminho direto continua na mesma pasta**: antes, a continuação ia para
  uma pasta nova, e o jogo ficava partido em duas.

**Correções**

- **Várias telas estavam sem som**: no menu do console, em Configurações, no Social, nos Mods, no
  Perfil e no assistente, andar, confirmar e voltar não tocavam nada. Essas telas tratam o botão
  antes de o som ser decidido e apagavam o aperto; agora o som usa os apertos guardados logo
  depois de ler o controle.
- **Tema PlayStation sem som fora do Início**: com os sons próprios do tema, andar nas
  Configurações, no painel do sistema, nos Downloads, no Social, no Perfil, nos Mods e no
  assistente não tocava, porque o tema só soava quando o foco do Início mudava. Agora soa.
- **Instalador que ignora a pasta pedida**: o jogo instalava, mas não entrava na biblioteca
  ("não sei onde o jogo foi parar"). Medido com o Luanti (NSIS, vai para `%LOCALAPPDATA%`) e o
  Unciv (MSI). Agora o Tungsten compara o que o instalador acrescentou ao Windows (Programas
  instalados e atalhos novos) e acha o jogo. MSI também recebe `INSTALLFOLDER` e
  `APPLICATIONFOLDER`, e o Unciv passou a instalar na pasta de downloads.
- **Jogo que abria sozinho depois de instalar** (o Luanti): o que roda de dentro da pasta
  instalada e nasceu durante a instalação é fechado.
- **Pasta vazia sobrando** quando o jogo vai para outro lugar: sai.
- **Dois instaladores ao mesmo tempo trocavam os jogos**: com vários downloads terminando juntos,
  o OpenRA entrou na biblioteca abrindo o Luanti. Os instaladores silenciosos agora rodam um de
  cada vez (o que também evita o Windows recusar dois MSI juntos).
- **O executável certo**: quando o instalador cria atalhos, vale o atalho principal, e não o maior
  `.exe` da pasta (o DOSBox Staging abria a versão com debugger; o VCMI agora abre o lançador).
- **Reinstalar um jogo já instalado** também acha a pasta (pela hora em que o instalador regravou
  o registro e os atalhos).
- **Instalador de tipo desconhecido** (aberto pelo A) e instalação que terminou com o Tungsten
  fechado também passam pela busca da pasta.
- **Zip corrompido**: mostrava um erro técnico em inglês e "A tenta de novo", que nunca
  resolvia. Agora diz "o arquivo baixado está danificado" e o A baixa de novo.
- **Jogo de PC tratado como ROM**: o OpenTyrian (zip) virava Clássico de Intellivision por causa
  dos dados `.int`. Pasta com executável de jogo agora é jogo de PC.

Inclui tudo da 1.19.16 (tema Xbox, intro e sons por pacote, o Firewall pelo controle), que não
saiu separada: as novidades dela estão no fim destas notas.

## Validação

- Testes automáticos, nenhuma falha (813).
- A porcentagem de verdade: um Inno aberto na tela, andando sozinho, teve a barra lida do 0% ao
  100% (101 leituras diferentes); o instalador do Visual C++ 2010 mostrou 0%, 45% e 100%; e a
  porcentagem do DISM, lida da saída dele num cano.
- O que faltar, e quando o instalador não instala, testados de verdade, como administrador:
  - um repack falso da FitGirl com setup Inno 7 (que o desempacotador não lê): o caminho direto
    desistiu sem gastar nada, o setup do repack instalou calado, e o Visual C++ 2010 que o jogo
    pedia foi instalado pelo `vcredist_x86.exe` da pasta `_Redist` do repack;
  - Visual C++ 2013 baixado do endereço da Microsoft, assinatura conferida, instalado calado;
  - instalador de 16 bits com um de 32 na pasta `WIN32`: o Windows recusou o primeiro sem
    janela nenhuma, e o jogo instalou pelo segundo;
  - Airshipper (MSI) tirado do pacote pela instalação administrativa, sem nada registrado no
    Windows;
  - assinaturas de verdade: Visual C++ 2005 a 2022, XNA 3.1 e 4.0, PhysX (NVIDIA), OpenAL
    (Creative); e um Visual C++ com um byte trocado, recusado;
  - os 8 instaladores reais da rodada abaixo instalados de novo, sem regressão, e o exame de cada
    um sem nenhum falso "falta".
- Instaladores de verdade, todos escondidos e sem clique, como administrador:
  - Inno com assistente inteiro (licença, pasta, menu Iniciar, tarefas, fim), respondido pelo
    Tungsten em 4,3 s;
  - VCMI (Inno silencioso, barra de 26% a 98%) e Luanti (NSIS, porcentagem estimada até 99%);
  - Install Creator (Clickteam). O desinstalador dele também foi respondido pelo Tungsten;
  - Airshipper (MSI), barra lida, inclusive com o serviço do Windows Installer já aberto;
  - 7-Zip autoextraível só com arquivos e com setup dentro; IExpress com setup dentro;
  - `.iso` com instalador dentro e `.iso` com o jogo pronto, desmontadas no fim.
- Mais tipos de instalador, com jogos de verdade, todos escondidos e sem clique,
  instalados, conferidos e desinstalados:
  - Half-Life: Uplink (Wise, de 1999), 2,8 s;
  - TripleA (install4j), na pasta escolhida, 5,4 s;
  - FINAL FANTASY XIV (InstallShield por trás da tela de região da Square Enix): o assistente
    inteiro respondido, a pasta trocada pelo "Browse...", barra lida;
  - osu! (Velopack), na pasta escolhida, 1,7 s;
  - Mudlet (Squirrel), 4,9 s;
  - Moonlight (WiX Burn), barra lida, 2,7 s;
  - Setup Factory 6 e InstallBuilder (o próprio instalador de cada ferramenta), 2,0 s e 4,1 s;
  - três autoextraíveis do WinRAR: só com arquivos, `Setup=` com `TempMode` e `Setup=` com
    `Path=`.
  Os desinstaladores interativos (FINAL FANTASY XIV, Half-Life: Uplink, Setup Factory) também
  foram respondidos pelo Tungsten.
- Sem amostra para testar de verdade: Advanced Installer e InstallAware. Eles vão com os
  argumentos documentados de cada um; se o modo silencioso falhar, o assistente é respondido
  como nos outros.
- Segunda rodada, 12 casos baixados e instalados de verdade, todos ao mesmo tempo: 7z (Adventures
  of Demo), NSIS (C-Dogs, vkQuake, OpenRA), Inno (DOSBox Staging, VCMI), dois MSI juntos
  (Airshipper, Unciv), zip com instalador dentro, título com `: " / ? < > *` e acento, zip
  cortado no meio e reinstalação. Todos certos.
- Download e instalação de verdade, cinco jogos livres, um por tipo: VCMI (Inno), Luanti (NSIS),
  Unciv (MSI), Teeworlds e OpenTyrian (zip). Os cinco terminaram jogáveis, nenhum ficou aberto,
  nenhuma pasta vazia sobrou.
- Ainda não validado nesta versão: o som ouvido tela por tela no app instalado, e o teste das duas
  telas com a TV ligada.

## Da 1.19.16, que não saiu separada

**Tema Xbox**

- **Configurações > Temas**: o novo tema **Xbox**, no layout do Xbox Series atual (a fileira de
  jogos, os cartões largos, o guia do botão Xbox), com a letra, os cantos e o foco do console
  também nas Configurações, nos Downloads, nas conversas e no perfil.
- **Intro e sons de um pacote**: em Configurações > Temas, baixar do link copiado ou escolher do PC
  um vídeo, sons soltos, um `.zip` ou um pacote do Playnite (`.pext` e `.pthm`). Nada vem embutido.

**Firewall pelo controle**

- **O aviso do Windows não aparece mais** enquanto o Tungsten está aberto. Quando um programa novo
  quer receber conexões da rede, um cartão ao lado pergunta: **A permite, B recusa**, e a regra
  fica criada. Os botões só valem um segundo depois de o cartão aparecer, para um A do jogo não
  responder sem querer. Ao fechar o Tungsten, o aviso do Windows volta como estava.

**Correções**

- Capas que faltavam em jogos baixados pelo app.
- As capas quadradas do tema voltam em toda abertura.
- Várias telas com "Jogo da TV sem foco": a barra e a memória das janelas funcionam.
- Os vídeos do PS5ish cobrem a tela inteira, sem o fio preto na borda.

**Validação da 1.19.16**: 779 testes automáticos, nenhuma falha; o Firewall no app de verdade
(permitir, recusar, botão cedo, dois avisos em fila) e o caminho sem o aviso do Windows num teste
real como administrador.
