# Downloads e Clássicos

## Real-Debrid

Em **Configurações → Real-Debrid**, escolha **Usar chave de API**. O teclado
da tela funciona com o controle; Menu confirma e B cancela. Também existe
o fluxo **Conectar pelo celular**. A chave é validada antes de aparecer como
conectada e guardada com DPAPI, vinculada ao usuário do Windows.

A atualização migra as credenciais antigas de `baixar.txt` para
`real-debrid.dpapi`. O arquivo de preferências passa a conter apenas destino
e quantidade de transferências. Uma chave recusada não substitui uma sessão
válida. Falhas ao gravar as configurações aparecem na interface.

Magnets, arquivos `.torrent` e links de hospedagem usam os endpoints próprios
do serviço. Conta Premium válida é necessária para os recursos pagos. Um 401
interrompe novas tentativas; a renovação OAuth é tentada uma vez quando há
credencial de renovação. O aplicativo não insiste indefinidamente com a chave.

## Torrent e fila

Magnets e URLs `.torrent` também baixam dentro do Matrix sem Real-Debrid. O motor é o
rqbit (`src/torrent_rqbit.rs`), em Rust, dentro do `torrent_host.exe`. Se em 60 segundos ele
não receber nada, ou der erro, a libtorrent (`native/torrent`) continua do mesmo ponto: ela
alcança pares que só aceitam conversa cifrada e torrents mantidos por servidor web, que o
rqbit não alcança. O processo é separado, sem terminal, e só existe enquanto há
transferência. A semeadura termina ao concluir.

Parar por bem guarda a lista do que já foi conferido, e retomar continua dali. A lista vale
uma vez só: se o PC cair ou o Matrix for encerrado à força, o disco é conferido inteiro, e a
linha mostra CONFERINDO enquanto isso.

### Velocidade medida

Em 25/12/2026, internet de 1 Gbps atrás de CGNAT, sem IPv6 no PC. MB baixados nos primeiros
25 segundos a partir do magnet, duas rodadas intercaladas por torrent (ISOs oficiais):

| Motor | Ubuntu 26.04 | Debian 13.8 DVD | Ubuntu Server 26.04 | Ubuntu 25.10 |
|---|---|---|---|---|
| libtorrent de fábrica (até a 3.1) | 1105 e 1312 | 461 e 495 | 366 e 335 | 485 e 170 |
| libtorrent ajustada (reserva) | 2368 e 1650 | 679 e 649 | 623 e 705 | 515 e 508 |
| rqbit de fábrica, 128 pares | 1701 e 1308 | 252 e 217 | 241 e 317 | 173 e 173 |
| **rqbit com 600 pares (em uso)** | **2410 e 2365** | **1051 e 867** | **1179 e 1116** | **748 e 445** |

Com o IPv6 ligado no PC (26/12/2026, uma rodada, em outro momento): 2438, 1267, 1612 e 1353 MB,
com 18 a 50 pares por IPv6 em cada um.

Os trackers do Ubuntu seguram quem repete o pedido em seguida: para repetir a medida,
reveze os torrents e espere entre um e outro.

### Vários ao mesmo tempo

Até 3 jogos baixam juntos, e Configurações > Downloads muda de 1 a 5 na hora (diminuir não para
quem já começou). Cada torrent roda no seu processo, com porta própria (26881 em diante), e os
novos levam menos pares quando já há outros: 600, 600, 400, 300 e 240. O espaço que falta aos
que estão andando é descontado do livre antes de outro começar no mesmo disco.

Medido em 26/12/2026: três torrents juntos por 40 segundos deram 2897, 639 e 280 MB:
3816 MB no total, uns 95 MB/s numa internet de 1 Gbps.

### Um na frente dos outros

Y numa linha de Downloads põe aquele jogo na frente; Y de novo devolve ao normal. Com as vagas
cheias, o último que entrou volta para a fila e continua depois. Os outros só são segurados se
isso apressar o escolhido: o Matrix mede com eles seguros e com eles soltos, fica com o melhor e
mede de novo a cada minuto e meio. Um torrent lento por falta de gente não segura ninguém à toa.

Medido em 26/12/2026 pela fila inteira: Ubuntu 25.10 ao lado do Ubuntu 26.04 fazia 16 a 25 MB/s;
com prioridade, assentou entre 53 e 71 MB/s, e o outro ficou em 7 a 9 MB/s.

### A pasta

O programa cria `Matrix` (ou `MatrixGames`) na raiz do disco. Quem usava `Vitrine` ou
`VitrineGames` passa a baixar na pasta nova; os jogos da antiga ficam onde estão e continuam na
biblioteca.

Antes dos metadados não há tamanho: a linha mostra BUSCANDO O TORRENT e quantos pares
respondem. Depois, percentual, tamanho, velocidade, tempo e pares. Sem receber nada
por 15 minutos, a tarefa libera a vaga e tenta de novo mais tarde, sem perder o que
veio.

A tela de Downloads recebe progresso a cada 500 ms enquanto está aberta.
Pausa/retomada não cria dois escritores para o mesmo arquivo. Baixar novamente
um item antigo atualiza os trackers e as opções de transporte da tarefa.

HTTP direto continua usando Range e validação de retomada. O caminho de
Real-Debrid pode cair para torrent; um link de hospedagem requer que o serviço
suporte aquele host. Ler uma fonte com sucesso não garante seeders, assinatura,
limite do host ou disponibilidade de todos os arquivos.

## Fontes

Adicione as URLs em **Configurações → Fontes** usando o teclado do controle.
Os JSONs seguem o formato `name` + `downloads` com `title` e `uris`.
Entradas com esquema inválido são ignoradas, sem impedir as outras entradas.

Na auditoria de 09/09/2026, os sete endereços antigos de hydralinks.cloud
retornaram HTTP 403 neste ambiente. Os snapshots comunitários de FitGirl,
DODI, Xatab, OnlineFix, KaosKrew, GOG e SteamRip disponíveis no repositório
[ArnamentGames/HydraLinks](https://github.com/ArnamentGames/HydraLinks)
responderam 200 e passaram pelo leitor da Vitrine. Nenhuma fonte configurada
pelo usuário foi substituída automaticamente. Snapshot não é garantia de
atualização; a auditoria não baixou os jogos listados.

## Clássicos instalados

Em **Configurações → Clássicos → Configurar Clássicos**:

1. Selecione a plataforma e o executável do emulador.
2. Adicione a pasta onde os jogos já estão no disco.
3. Escolha **Atualizar biblioteca**. Eles aparecem na categoria Clássicos.

O navegador de arquivos é parte da interface DX12 e aceita direcional, A e B.
**Localizar emuladores instalados** procura nas pastas de emuladores, Downloads
e no diretório de emuladores da instalação Hydra anterior. Isso não exige
executar Hydra. Remover uma pasta da busca nunca apaga os jogos.

| Plataforma | Emulador | Entradas reconhecidas |
|---|---|---|
| PlayStation | DuckStation | CUE, CHD, M3U, PBP |
| PlayStation 2 | PCSX2 Qt ou legado | CHD, CSO, ISO, MDF em pasta configurada |
| PlayStation 3 | RPCS3 | `USRDIR/EBOOT.BIN` |
| Xbox 360 | Xenia | XEX, imagem XGD identificada e contêiner GOD completo |
| Nintendo Switch | Ryujinx | NSP, XCI |

O aplicativo passa cada argumento separadamente e acompanha o processo do
emulador. Os executáveis, BIOS, firmware e configurações do emulador precisam
estar instalados. O scanner não importa histórico ou jogos possuídos na conta
Xbox. Desde a 1.8.4, Xbox 360 resolve capas pelo Title ID no XboxUnity, PS3 usa
arte local e as cinco plataformas aceitam imagens ao lado do arquivo do jogo.
Consulte [Capas dos Clássicos](CLASSICS-ART.md) para formatos e limites.

## Limites de validação desta versão

Os testes usaram arquivos sintéticos, servidores locais e executáveis ocultos.
A chave Real-Debrid atualmente configurada respondeu 401 numa consulta de
leitura; uma transferência Premium real aguarda uma chave autorizada.
Os jogos comerciais e emuladores reais não foram iniciados na tela do usuário.

O retorno Guide é medido até o processamento/submissão DX12 em teste oculto.
Isso não mede USB/Bluetooth, ativação física de outro aplicativo ou pixels no
monitor. Áreas protegidas do Windows, como UAC e a tela de segurança, continuam
sob controle do sistema operacional.
