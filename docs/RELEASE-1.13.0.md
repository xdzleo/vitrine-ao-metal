# Vitrine 1.13.0 — Switch 2 pelo Lichii, aba Recomp, chamadas no Discord e jogo remoto

Jogos de Nintendo Switch 2 abrem pelo Lichii, com a capa certa na biblioteca e no catálogo. Uma
aba nova, **Recomp**, instala ports nativos de clássicos a partir da sua própria cópia do jogo.
O Discord ganha chamadas de voz e vídeo, a party do Xbox fala sem abrir o Chrome, e a Vitrine
transmite este PC ou conecta a outro pelo protocolo do Parsec.

> A atualização pelo menu funciona a partir da 1.10.0 (o supervisor não mudou). De uma 1.9.x,
> instale pelo Setup.

**Nintendo Switch 2 pelo Lichii**

- Em Configurações › Emuladores, **Nintendo Switch 2 · Lichii**: a Vitrine baixa a versão oficial
  mais recente (`zortos293/Lichii`) e deixa em modo portátil (pasta `user` ao lado do
  `lichii.exe`). **Detectar** também acha um Lichii que já esteja em Downloads.
- Quais jogos vão para o Lichii: todo `.nup` (o formato do Switch 2); `.nsp` e `.xci` numa pasta
  chamada "Switch 2", "Switch2", "NS2" ou "Nintendo Switch 2"; e o que estiver nas pastas de
  jogos cadastradas no próprio Lichii. O resto dos `.nsp`/`.xci` continua no Ryujinx.
- O jogo abre direto em tela cheia (`-f -g`), com o nome limpo (sem `[ID][versão]`).
- Capa pelo ID do jogo na busca da Nintendo (os IDs do Switch 2 começam com 04).
- Chaves e firmware não vêm com a Vitrine: o aviso diz onde pôr o seu `prod.keys`
  (`Lichii\user\keys`); o firmware entra pelo menu Tools do Lichii.

**Capas de Switch 2 no catálogo**

- Jogos `[NUP]` das fontes ganham a capa do Switch 2: primeiro a caixa de Switch 2 do LaunchBox,
  depois a imagem da Nintendo e só então o que o nome encontrar. Antes, o nome casava com o jogo
  antigo de mesmo nome (o Ocarina of Time vinha com a arte do Nintendo 64).
- Na primeira abertura do catálogo, a base do LaunchBox é baixada de novo uma vez (~110 MB, em
  segundo plano) para incluir as caixas de Switch 2.

**Aba Recomp**

- Ports nativos de clássicos, a partir da sua cópia: o catálogo do recomp-launcher (compilado
  na hora pelo `setup.ps1` de cada projeto) e ports prontos baixados do GitHub de cada projeto:
  Ship of Harkinian (Ocarina of Time), 2 Ship 2 Harkinian e Zelda64Recomp (Majora's Mask),
  Dragon Ball GT: Final Bout e Budokai Tenkaichi 3. Projetos ainda sem versão para Windows
  (Budokai HD, Devil May Cry) aparecem marcados.
- A cópia é procurada na Steam, nas bibliotecas e nas pastas comuns; Y digita o caminho.
  A instala ou joga, X atualiza o catálogo ou cancela. O port instalado entra na biblioteca.
- Ocarina Recomp (Switch 2, versão 1.1.1) pelo instalador oficial do projeto, a partir da sua
  cópia. Reserve 40 GB livres e de 30 minutos a 2 horas.
- Nada do jogo vem da Vitrine: sem a sua cópia, o port não instala.

**Discord: chamadas de voz e vídeo**

- Chamadas em DMs, grupos e canais de voz, com a criptografia de ponta a ponta (DAVE) que o
  Discord exige. A tela é a mesma das chamadas do WhatsApp: A/B atende ou recusa, X silencia,
  Y desliga, com toque.
- Vídeo-chamada: o vídeo dos outros aparece na tela e o botão Menu liga e desliga a câmera.
- A tela de Amigos perdeu a barra do alto e ganhou espaço para as conversas.

**Party do Xbox com voz**

- Aceitar convite (A), convidar (X), sair (Y), microfone e uma pílula na tela durante a party.
- A voz é feita pela própria Vitrine (WebRTC em Rust), sem abrir o Chrome.

**Jogo remoto**

- Configurações › Jogo remoto: transmitir este PC ou conectar a outro, pelo protocolo do Parsec
  (lowlat), com a sua conta. A sessão de cliente roda num processo à parte.
- Controle virtual pelo ViGEmBus (instalador oficial, assinatura conferida), só se você pedir.

**Terminal**

- Com a Vitrine aberta, `vitrine_cli.exe` manda downloads para a mesma fila e mostra o progresso
  em JSON: `download <endereço>`, `download --source <fonte> --match <título>` e `queue`.

**Limites conhecidos**

- Lichii: o download oficial e a detecção foram conferidos de verdade (o jogo `.nup` desta
  máquina foi achado, com nome e capa), mas abrir um jogo pela Vitrine com `-f -g` ainda não foi
  testado.
- Catálogo: as 14 entradas de Switch 2 de uma fonte real saíram com a capa certa num teste com
  as bases reais; a tela do catálogo com elas não foi conferida.
- Recomp: o Zelda64Recomp foi instalado de verdade do GitHub; compilar um port do
  recomp-launcher, o Ship of Harkinian com uma ROM real e o Ocarina Recomp não foram testados
  de ponta a ponta. O GitHub limita consultas sem conta (60 por hora): sem resposta, o port
  continua instalável e a release é conferida na hora de instalar.
- Discord: voz e vídeo não foram testados com conta real nem com outra pessoa.
- Party do Xbox: entrou e saiu de uma party de verdade sem o Chrome; o áudio com outro membro
  ainda não foi ouvido nem enviado.
- Jogo remoto: login no Parsec, transmitir, conectar e o controle virtual não foram executados
  com uma conta real.
