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

Magnets e URLs `.torrent` também baixam dentro da Vitrine sem Real-Debrid.
Magnet usa a libtorrent, pela mesma ponte do Hydra, e URL `.torrent` usa o
executável oficial aria2 com comunicação local autenticada. Os dois rodam em processo
separado, sem terminal, e só são iniciados quando há transferência. O encerramento da
Vitrine encerra o transporte; os blocos verificados permanecem no destino. A
semeadura termina ao concluir. Retomar um magnet confere o disco antes de continuar,
e a linha mostra CONFERINDO enquanto isso.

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
