# Vitrine 1.9.9 — Consoles retrô, conquistas em todo jogo e ponte para o Xbox

Os Clássicos ganharam o RetroArch com 30 consoles e os emuladores de PS1, PS2, PS3, Xbox 360
e Switch baixados e configurados pela própria Vitrine, todos com capa. As conquistas chegam
em tempo real nos repacks e nos jogos retrô (RetroAchievements), e a conquista ganha num
repack ou na Steam é levada para a conta Xbox quando o jogo existe lá. A ficha toca o trailer
do jogo, e a Home e a Biblioteca ganharam movimento de console.

**Emuladores, baixados e configurados sozinhos**

- Em Ajustes › Emuladores, "Baixar todos os emuladores" (ou um por um) traz a versão
  oficial mais recente de DuckStation (PS1), PCSX2 (PS2), RPCS3 (PS3), Xenia Canary
  (Xbox 360) e Ryujinx (Switch), cada um portátil em `%LOCALAPPDATA%\Vitrine\Emuladores`.
  Atualizar mantém configuração, BIOS e saves.
- O RPCS3 vem com o firmware do PS3, baixado do servidor de atualização da própria Sony e
  instalado sem janela.
- A pasta de downloads da Vitrine vale como pasta de jogos de todos os emuladores: a ROM
  baixada aparece nos Clássicos com o emulador certo, e não na Biblioteca como jogo de PC.
- Reconhecimento estrito na pasta de downloads: ISO de PS2 só com a marca `PLAYSTATION` do
  disco (ISO de jogo de PC nunca vira PS2); CHD separado por tipo de mídia (CD → PS1,
  DVD → PS2, GD-ROM → Dreamcast).
- **Corrigido:** jogo baixado aparecia nos Clássicos e dizia "fora das pastas
  configuradas" ao abrir.

**RetroArch: 30 consoles retrô**

- "Consoles retrô" › "Baixar RetroArch e núcleos": a versão estável oficial (1.22.2) e um
  núcleo do buildbot do libretro para cada console, portátil e em tela cheia.
- Atari 2600, 7800, Lynx e Jaguar; ColecoVision; Intellivision; NES, Famicom Disk System,
  SNES, N64 e Virtual Boy; Game Boy, Color, Advance e DS; SG-1000, Master System, Game Gear,
  Mega Drive, 32X, Sega CD, Saturn e Dreamcast; PC Engine e PC Engine CD; Neo Geo Pocket e
  Color; WonderSwan e Color; 3DO.
- Cartucho pela extensão (única por console; `.bin` de Mega Drive pelo cabeçalho `SEGA`).
  Disco pela assinatura gravada nele (Sega CD, Saturn, 3DO, PC Engine CD); CHD pelo nome da
  pasta.
- A página mostra, console a console, "Pronto" ou "falta a BIOS", e onde colocá-la.

**Capas em todos os sistemas**

- Xbox 360: XboxUnity pelo Title ID lido do jogo, como no Aurora.
- PS3: GameTDB pelo `TITLE_ID` do `PARAM.SFO`, depois libretro; o `ICON0` só por último.
- PS1, PS2 e os 30 consoles retrô: libretro-thumbnails, o banco do próprio RetroArch. A
  lista de cada console é baixada uma vez por semana e o nome certo é achado mesmo quando a
  ROM não está escrita igual ("Nights" acha "NiGHTS"; com ou sem região; marcas como `[!]`).
- Switch: pelo Title ID (nome do arquivo ou ticket do NSP), a foto da caixa da Nintendo,
  depois o GameTDB pelo código de produto, depois a arte quadrada oficial.
- A imagem posta ao lado da ROM continua tendo prioridade.

**Conquistas em tempo real**

- **Repacks:** a Vitrine lê, a cada 1,5 s, os arquivos dos emuladores da Steam (CODEX, RUNE,
  OnlineFix, Goldberg/GSE, RLD!/DODI, EMPRESS, SKIDROW, CreamAPI, SmartSteamEmu,
  Razor1911 — os caminhos e formatos do Hydra). Só o que for ganho com o jogo aberto vira
  notificação. Nome, descrição e ícone vêm da página pública de conquistas da comunidade
  Steam, em português quando há.
- **Goldberg sem lista:** antes de abrir um repack com Goldberg sem
  `steam_settings/achievements.json`, a Vitrine escreve a lista (só em DLL que é mesmo o
  Goldberg, nunca por cima de lista existente, `hidden` como texto). Sem ela o Goldberg não
  desbloqueava nada.
- **RetroAchievements:** "Entrar no RetroAchievements" pede usuário e senha pelo teclado da
  tela; só o token fica guardado (protegido pelo Windows). O RetroArch ganha as conquistas
  com a conta, e a notificação mostra nome, descrição, pontos e emblema ~1 s depois da
  confirmação do servidor (lida do log do rcheevos).
- **Xbox:** consulta a cada 6 s (antes 15 s).

**Ponte Steam e repack → Xbox**

- Conquista ganha na Steam ou num repack é desbloqueada também na conta Xbox quando o jogo
  existe lá, casada pelo nome; a notificação ganha o selo com o gamerscore só depois que o
  Xbox confirma, sem notificação duplicada.
- O jogo não precisa estar no histórico do Xbox: o Title ID sai do dbox.tools (o mesmo do
  XAU) e, quando ele não tem o jogo, do catálogo da Microsoft Store. Repack é procurado
  pelo nome oficial da Steam. Guardado em `xbox-titulos.json`.
- **Conquistas por eventos:** jogos que só aceitam telemetria usam os moldes do XAU oficial
  (`Events-Data`, 82 jogos, renovados toda semana) e um token de eventos emitido pela
  própria conta do Windows (sem capturar tráfego, sem administrador). O selo continua só
  com a releitura da conquista na conta (até ~30 s nesses jogos).
- **Corrigido no xau-rs:** Title ID do dbox só com algarismos (o Cuphead, `25273293`) era
  lido como decimal e ia para o título errado.

**Ficha, Home e Biblioteca**

- A ficha toca o trailer do jogo (DASH da Steam montado em MP4 e decodificado pelo Media
  Foundation do Windows, sem codec embarcado), mudo e em laço, e mostra as capturas da loja;
  LB/RB trocam. O que já veio fica em `%LOCALAPPDATA%\Vitrine\midia`.
- Página de conquistas da ficha: anel de progresso que se enche ao entrar, porcentagem,
  obtidas/faltam/gamerscore e cartões grandes em três colunas, com secretas ocultas. A
  rolagem para na última fileira.
- Home de console: a arte do jogo em foco ocupa a tela, menu de pílulas com lente que
  desliza, anel que anda de capa em capa. A grade da Biblioteca desliza ao trocar de aba.
- Movimento por molas, medido num laboratório (`scripts/motion_lab.py`) antes de ir para o
  app; opção "Animações sempre ligadas" para quem tem as animações do Windows desligadas.

**Contas**

- Toda conta Xbox guardada vale também como conta da loja (menos a que for tirada da loja à
  mão, que fica lembrada).
- Licença recusada pelo Xbox agora deixa um diagnóstico com rótulos fixos e códigos de
  falta, sem ecoar ticket, licença ou URL.

**Limites**

- RetroAchievements, conquista retrô ao vivo e ponte para o Xbox verificados em código, nos
  formatos reais dos servidores e na conta real só em leitura; nenhuma conquista foi
  desbloqueada de verdade durante os testes.
- BIOS do PS1/PS2, chaves do Switch e BIOS de Sega CD, Saturn, PC Engine CD, 3DO, Lynx,
  ColecoVision, Intellivision e FDS precisam vir do aparelho da pessoa.
- Neo Geo de arcade fica de fora: as ROMs precisam continuar em `.zip`.
- Repack com o arquivo de conquistas dentro da pasta do jogo ainda não é lido.
- Jogo só de Xbox 360 (ex.: Batman Arkham Asylum) não recebe a ponte.
