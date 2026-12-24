# Fontes do Hydra e Real-Debrid — auditoria de 20/10/2026

Referência: Hydra v4.2.0 (15/10/2026). A versão não mudou o formato das fontes.

## O que o Hydra 4 faz de diferente

No Hydra 4, o cliente **não lê** o JSON da fonte: envia o endereço ao servidor
da Hydra (`POST /download-sources`), que baixa, interpreta e casa os títulos
com os jogos. A Vitrine baixa e interpreta localmente, no mesmo formato
(`{name, downloads:[{title, uris, uploadDate, fileSize}]}`). Consequência: o
que bloqueia um programa comum bloqueia a Vitrine, mas não o Hydra.

## As 79 fontes da biblioteca oficial (library.hydra.wiki)

| Resultado | Fontes |
|---|---:|
| Baixaram e o parser de produção aceitou | 44 |
| Bloqueadas pela verificação anti-robô do Cloudflare (403) | 17 |
| Mortas para qualquer cliente (404, 451, sem resposta) | 18 |

As 17 bloqueadas incluem as mais populares, todas em `hydralinks.cloud`:
FitGirl, DODI, SteamRIP, Online-Fix, Free GOG, Xatab, Empress, KaOsKrew,
Tiny-Repacks, AtopGames, Gamebounty, RexaGames, PsxRoms, ROMs Português e
Dyren, além da David Kazumi. Todas respondem `cf-mitigated: challenge`, a
verificação gerenciada do Cloudflare, que só passa com uma pessoa num
navegador. **A verificação não é contornada**, nem por API de terceiros:

1. A fonte é cadastrada normalmente. A Vitrine detecta a verificação e marca
   a fonte como protegida, e o cartão de Fontes mostra quantas são.
2. **Configurações → Fontes → Verificar fontes protegidas** abre cada uma no
   navegador padrão, onde a verificação normalmente passa sozinha.
3. A pessoa salva o `.json` (Ctrl+S) na pasta Downloads. A Vitrine observa a
   pasta por 15 minutos, aceita o ` (1)` que o navegador acrescenta, recusa
   um HTML salvo por engano e importa o arquivo **ligado ao endereço
   original**.
4. "Atualizar fontes" tenta a rede primeiro. Se o site pedir verificação de
   novo, mantém a cópia importada em uso e avisa.

Também é possível cadastrar direto um arquivo local (`D:\fontes\fitgirl.json`
ou `file:///...`). FitGirl e SteamRIP têm ainda cópias públicas no GitHub
(por Vinikjkkj), que respondem normalmente.

As 18 fontes mortas respondem 404, 451 ou não respondem a ninguém, e isso
vale também para a sincronização do servidor da Hydra. Se ainda aparecem
jogos delas no Hydra, é a cópia que o servidor guardou quando o endereço
existia.

Nenhuma das 44 fontes alcançáveis foi recusada por tipo de campo.

## Para onde cada link vai (`queue::route_of`)

| Rota | Exemplos |
|---|---|
| Torrent (nativo; RD se houver conta) | `magnet:`, `.torrent` |
| Só Real-Debrid | 1fichier, mediafire, mega, rapidgator, send.cm, uptobox |
| Nativo | pixeldrain `/u/{id}` → `/api/file/{id}?download`, nome e tamanho por `/info` |
| Sem caminho (vai ao navegador) | gofile, datanodes, vikingfile, rootz, buzzheavier, qiwi, akirabox, megadb, filekeeper, files.fm, páginas de paste |
| Direto | o resto; uma resposta `text/html` é recusada e cai para o próximo caminho |

A lista do RD foi conferida em `GET /rest/1.0/hosts/domains`, que é público.
Gofile **não** está lá. Antes desta revisão ele ia só para o RD, que é
falha garantida. Pixeldrain ia como "direto" e gravaria a página HTML.

Nas 44 fontes há 728.315 títulos:

- 89,9% baixam sem conta.
- 4,7% só com Real-Debrid.
- 5,5% não têm caminho e abrem no navegador.

## Real-Debrid

Fluxo: `device/code` → `device/credentials` → `token` (client_id público);
`torrents/addMagnet` → `selectFiles` → `info` → `unrestrict/link`. Antes de
adicionar, procura o torrent pelo hash e confere `activeCount`. O token
também pode ser colado ou digitado.

Conferido ao vivo, sem conta:

- O pedido de código responde com o client_id público (código de 8 caracteres, 15 min).
- "Ainda não autorizado" volta como espera, não como erro.
- Um token inválido vira `SemToken`, que trava novas chamadas e protege a conta de bloqueio.

Com conta Premium real (magnet → link → download), o fluxo **não** foi
exercitado nesta auditoria. Os testes locais usam um servidor de fixture.

## Reproduzir

Baixe os JSON numa pasta (sem baixar jogos) e rode:

```
VITRINE_SOURCE_AUDIT_DIR=<pasta> cargo test --release --bin vitrine hydra_library_sources_audit -- --ignored --nocapture
cargo test --release --bin vitrine real_debrid_live -- --ignored --nocapture
```

## Cadastrar e gerenciar fontes, como no Hydra

Configurações → Fontes:

- **Adicionar fonte**: copie o endereço (o botão "Copy" da biblioteca serve) e
  aperte A; o campo abre preenchido. MENU salva. Também dá para digitar com o
  controle ou usar o caminho de um `.json` local.
- **Validar antes de salvar**, como o "Validar" do Hydra. A fonte é baixada e
  interpretada antes de entrar na lista. Endereço morto, JSON inválido ou
  fonte sem jogo baixável não são salvos, e a tela diz o motivo. Uma fonte
  repetida também não entra. A exceção é a protegida pelo Cloudflare: ela
  entra marcada para a verificação no navegador.
- **Lista das fontes salvas**, abaixo das ações. Cada linha mostra o nome, os
  jogos e a hora da última atualização, ou o problema da última busca. A
  lista rola com o direcional.
- **A** sobre uma fonte atualiza só ela. **X** arma a remoção e o segundo X
  remove; B cancela.

Tudo fica em `%LOCALAPPDATA%\Vitrine`:

- `fontes.txt`: um endereço por linha, editável no Bloco de Notas.
- `fontes\`: a cópia de cada fonte.
- `fontes-estado.json`: a última atualização e o último problema de cada fonte.

O estado sobrevive a fechar e abrir o app, inclusive a marca de "protegida".

## Capas de catálogos grandes

Com fontes grandes, o catálogo passa de 40 mil títulos. O vetor de capas
tentava crescer até esse número, mas o Direct3D 12 aceita no máximo 2048
fatias. A criação da textura falhava com "parâmetro incorreto" e **o app
fechava**. Isso aconteceu também na v1.9.0, conferido com o executável
publicado. O vetor passou a parar em 2048 fatias, e as capas além disso ficavam no
degradê: com 5.300 capas no disco, mais de 3.000 nunca eram desenhadas, e quais
dependia só do nome do arquivo.

Agora a placa guarda só o que está perto da tela (`cover_array.rs`): 1.024 vagas,
cerca de 400 MB. Quem aparece pede a capa, e a vaga vem de quem está há mais tempo
sem aparecer. Rolando o catálogo real de ponta a ponta, o quadro levou 0,56 ms de
trabalho (mediana), com pico de 200 MB de RAM.

De onde vem a capa de cada jogo, nesta ordem:

1. **Lista da Steam.** O título é tentado em várias formas (`steam::candidatos`):
   inteiro, sem versão ("Valheim 0.218.21"), sem pacote (": Digital Deluxe Edition").
   A comparação ignora espaço e trata "II" como "2". Nome igual ganha de nome parecido.
2. **Busca da loja**, para o que a lista espelhada não tem (DiRT Rally, Blood Bowl 3).
   Uma pergunta a cada 1,6 s, uma vez por título; o resultado fica em
   `steam-busca.json`. Só vale nome igual: capa nenhuma é melhor que a de outro jogo.
3. **Arte de verdade da loja**, quando `library_600x900.jpg` dá 404 (jogos antigos
   usam `portrait.png`, novos têm hash no caminho). A API `IStoreBrowseService/GetItems`
   é pública e diz o arquivo certo.

Medido em três fontes reais (FitGirl, DODI e uma terceira): de 4.357 jogos com capa
em 6.954 (63%) para 5.340 em 6.198 (86%). O total caiu porque o mesmo jogo em duas
fontes agora vira um cartão só. Os que sobram quase sempre não estão na Steam
(emuladores de Switch, Battle.net, Microsoft Store) e ficam com a capa provisória.
A auditoria é o teste `auditoria_das_capas`.

## Catálogo como o Hydra: um jogo, várias opções

Antes, cada repack virava um cartão, com o nome cru da fonte ("#BLUD Free
Download", "#BLUD Build 16031108 + …"). Agora o catálogo agrupa por jogo:

- A chave é o identificador da Steam, casado pelo nome limpo. O limpador tira
  versão, build, "Free Download", etiquetas e grupos ("-TENOKE", "-GOG"…).
  Sem casamento, o nome limpo agrupa sozinho.
- O cartão leva o nome e a capa oficiais da Steam.
- A ficha lista as **opções de download** de todas as fontes: fonte, nome do
  repack, tamanho, data e por onde vai baixar (torrent sem conta, direto, só
  com Real-Debrid ou navegador). Cima/baixo escolhe; Baixar usa a escolhida.
- Cada opção usa o **melhor** link do repack, não o primeiro. A FitGirl
  publica a página de paste antes do magnet.

Medido com quatro fontes reais (FitGirl, SteamGG, Shisuy, SteamRIP): 43.647
repacks viram **22.154 jogos**. 80,5% dos repacks casam com a Steam, 72% dos
jogos ficam com capa oficial, e 8.764 jogos têm mais de uma opção.

**A lista da Steam mudou.** A Valve removeu `ISteamApps/GetAppList/v2`, que
agora responde 404. Era de lá que vinham nome e capa, e por isso as capas do
catálogo estavam quebradas. O índice agora tenta o endereço antigo e depois o
espelho público `jsnli/steamappidlist`, que é regenerado todo dia.

## Downloads conferidos de verdade

Os testes ao vivo passam pela fila real, a partir de uma fonte no formato do
Hydra, **sem conta Real-Debrid**. O conteúdo é legal: domínio público no
archive.org e a imagem do Debian.

| Rota | Resultado |
|---|---|
| Link direto (archive.org) | pronto em 10 s, tamanho conferido, marcador escrito |
| `.torrent` (archive.org, 35 arquivos, 9,4 MB) | pronto em 220 s pelo motor nativo |
| Magnet (Debian 13.7 netinst) | metadados em ~4 s, 40,9 MB de 756 MB em 8 s |

Nenhum jogo das fontes foi baixado nesses testes.

**Corrigido no caminho:** sem conta Real-Debrid, o botão Baixar entregava o
magnet ao Windows e não fazia nada sem um cliente de torrent instalado, embora
o motor nativo existisse desde a 1.8.2. Agora tudo passa pela fila, que
escolhe o caminho.

Também corrigido: a normalização de nomes cortava texto no meio de um
caractere acentuado antes de " edition", e o programa cairia assim que o
índice da Steam voltasse a carregar (`panic = "abort"`).

```
cargo test --release --bin vitrine fonte_real_baixa -- --ignored --nocapture
cargo test --release --bin vitrine magnet_real_obtem -- --ignored --nocapture
```

## O botão "Install" da biblioteca

`library.hydra.wiki` abre `hydralauncher://install-source?urls=<endereço>`. Ao
abrir, o supervisor registra esse protocolo para o usuário, sem tomar o lugar de
um Hydra instalado: quem tiver os dois continua com o Hydra respondendo ao botão.

O clique cadastra a fonte de uma vez e leva a Ajustes → Fontes, abrindo a Vitrine
se ela estiver fechada. O Hydra pede confirmação num modal; aqui, por escolha, não
há esse passo. O custo: qualquer página pode cadastrar uma fonte. Ela aparece em
Fontes, sai com dois X e só entra se for uma fonte válida. Só `http(s)` é aceito, e
o resto da linha de comando é ignorado (`src/deep_link.rs`). Cada link recebido
deixa `link-recebido` ou `link-recusado` em `%LOCALAPPDATA%\Vitrine\recovery.jsonl`:
se o clique não deixar rastro, o navegador nem chamou a Vitrine.

No Firefox, a primeira vez pergunta: marque "sempre permitir" e os cliques seguintes
vão direto. Quem pede é o navegador, e a Vitrine não tem como pular esse passo.

**Testar exige abrir a Vitrine fora de contêiner.** Aberta por um app empacotado em
MSIX (o Claude Desktop, por exemplo), ela grava o protocolo e o perfil num registro e
numa pasta privados desse app: `reg query` e `rundll32` de dentro dele veem tudo
funcionando, mas o Explorer e o navegador não veem, e o clique termina em "We can't
open this link" ou em nada. O Firefox pede ao Explorer para abrir o link, então é
esse o caminho a testar. Instalada normalmente, a Vitrine não passa por isso.

O Hydra não baixa a fonte: manda o endereço para o servidor dele
(`POST /download-sources`), que busca do lado de lá, e por isso o Cloudflare não o
atrapalha. A Vitrine baixa direto. Bloqueada em `hydralinks.cloud`, ela usa a cópia
pública de mesmo nome em `ArnamentGames/HydraLinks`, quando existe, e avisa na
linha da fonte. Essa cópia está parada desde fevereiro de 2025. Sem cópia, vale a
verificação no navegador descrita acima.

Desinstalar a Vitrine deixa a chave em `HKCU\Software\Classes\hydralauncher`
apontando para um arquivo que não existe mais; o Hydra, se instalado depois,
assume o protocolo normalmente.
