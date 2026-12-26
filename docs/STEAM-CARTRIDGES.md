# Os jogos do Matrix na biblioteca da Steam

Com a opção ligada (Configurações, Aplicativos, "Jogos do Matrix na Steam"), os jogos que não são
da Steam aparecem nela com a página completa. Vem desligada de fábrica.

A página é a da própria Steam. O plugin [Steam Cartridges](https://github.com/gunCannoli/steam-cartridges)
(MIT, para o [Millennium](https://steambrew.app)) entrega os dados às peças dela, e o Matrix
entrega ao plugin o que já sabe, sem chave de IGDB ou ScreenScraper. Nenhum trecho do plugin foi
copiado para cá: só o formato dos arquivos dele é usado.

## Como se usa

1. Instale o Millennium. O botão do Matrix abre a página oficial.
2. No Matrix, "Instalar o Steam Cartridges" baixa a versão publicada pelo autor e confere o SHA-256.
3. Nos plugins do Millennium, ligue o Steam Cartridges.
4. Ligue "Jogos do Matrix na Steam". A gravação espera a Steam fechar, ou use "Atualizar a Steam agora".

Desligar tira tudo o que é do Matrix e devolve o que havia antes.

## Quem faz o quê

| Arquivo | Papel |
|---|---|
| `cartuchos.rs` | o serviço: quando montar, quando gravar, o que dizer na tela |
| `cartuchos_preparo.rs` | junta as fontes, casa com a loja, baixa as artes |
| `cartuchos_ficha.rs` | nome limpo, descrição, datas, categorias, casamento e comparação com o nativo |
| `cartuchos_arte.rs` | tamanhos e recortes iguais aos da Steam |
| `cartuchos_plano.rs` | o que gravar e o que desfazer, com o livro do que é nosso |
| `cartuchos_plugin.rs` | detectar, baixar, conferir e instalar o plugin |
| `cartuchos_abrir.rs` | o botão Jogar: `vitrine_shell --jogo <id>` pede ao Matrix e espera o jogo fechar |
| `cartuchos_editor.rs` | a edição da ficha no Matrix |

## Quais jogos vão

Todos os instalados que não são da Steam, sozinhos: entrou no Matrix, vai na próxima vez que a Steam
fechar. Os atalhos que o Matrix criava antes desta opção também ganham a página. Se a pasta de um
deles não é mais uma das do Matrix, o atalho continua abrindo o jogo direto.

Recompilação usa o nome e o console do jogo que ela refaz (Burst Limit Recompiled é o Dragon Ball Z:
Burst Limit de Xbox 360), do estado que a aba Recomp guarda.

## Travas

- `shortcuts.vdf` só é escrito com a Steam fechada, com cópia de segurança e troca de uma vez só.
- `cartuchos.json` guarda o que foi gravado e a soma de cada arquivo. O que tem outra soma é da
  pessoa e fica como está. As artes trocadas ficam em `cartuchos/originais` e voltam ao desfazer.
- Atalho apagado na Steam não volta. Jogo em disco desligado não é jogo apagado.
- Chave, token e e-mail nunca vão para o plugin.
- Uma versão antiga do Matrix apaga das preferências a opção que não conhece. Sem a linha no
  arquivo, vale o que está na Steam; assim voltar para a versão nova não tira os jogos de lá.

## Casamento com a loja

O nome tem de ser o mesmo. Dois jogos com o mesmo nome só se separam pelo ano. Um ano de diferença
passa; mais que isso, só quando a loja recebeu o jogo depois, há um só com o nome idêntico e o
estúdio é o mesmo. Jogo de console e recompilação não casam sozinhos: o da loja é outra versão.
Na dúvida não casa, e a pessoa escolhe na ficha do jogo.

## Campo a campo

| Campo | De onde vem no Matrix | Jogo que existe na Steam | Clássico ou exclusivo |
|---|---|---|---|
| Capa, capa larga, fundo | arquivos da loja; LaunchBox | igual, o mesmo arquivo | montado nos mesmos tamanhos |
| Logo, posição e tamanho | dados do cliente; cópia pública por número do jogo | igual | logo do LaunchBox, posição padrão |
| Sem logo | idem | igual: a Steam escreve o nome | igual |
| Ícone | loja; capa; ícone do programa | igual | parecido |
| Nome | loja; nome limpo | igual | igual em estilo |
| Última sessão e tempo de jogo | histórico do Matrix; o tempo também do Xbox | igual | igual |
| Descrição, estúdio, distribuidora, série, data | loja; LaunchBox | igual, na língua da Steam | descrição em inglês |
| Conquistas e raridade | repack, loja, emulador, RetroAchievements, TrophyNX, Xbox | igual em aparência | igual em aparência |
| Notícias, comunidade, guias, loja | número da loja | igual | impossível: não existem |
| Um jogador, controle e afins | loja; LaunchBox | igual | o que se sabe |
| Nuvem, cartas, Oficina, família, Remote Play | | impossível: serviço da conta | impossível |
| Link "Suporte", seta ao lado de Jogar | | impossível | impossível |
| Conquistas e horas no perfil, "jogando" para os amigos | | não é feito de propósito | não é feito de propósito |

A cópia pública usada para o logo é `api.steamcmd.net`. O pedido leva só o número do jogo.

## Conquistas

- Repack: a lista da Steam, com o que o emulador da Steam da pasta gravou. Sem emulador (a cópia
  veio de outra loja), a lista oficial aparece toda por alcançar.
- Xbox 360: o arquivo do Xenia. Antes de o jogo abrir pela primeira vez, a lista oficial do Xbox,
  pelo número que está no arquivo do jogo.
- Recompilação de jogo de Xbox 360: a lista do jogo de mesmo nome no perfil do Xbox da pessoa. De
  PS2, Game Boy e afins: RetroAchievements. O que o port conta sozinho não é lido.
- GTA VI: o arquivo do emulador, com a imagem e a raridade do Xbox, pelo número da conquista.
- PS2, Super Nintendo e afins: RetroAchievements, só com a conta conectada.
- Switch: TrophyNX, quando há lista para o jogo.
- Conquista sem imagem recebe a do Xbox de mesmo nome, se as listas são do mesmo jogo. Sem par,
  fica o ícone do jogo.

O Xbox é só lido, com a conta que já está no Matrix, e nada dela vai para o plugin.

Manias do plugin que o código contorna: ao abrir a página, ele troca a ficha da loja por uma
sem a linha "Conquistas" (por isso a nossa vai fixa quando há conquistas); e ele só relê um pacote
quando o texto muda (por isso a soma dos ícones vai no nome do `exe`, que não existe de verdade).
Pacote com um campo que ele não conhece é recusado inteiro. A lista já montada fica em
`achievements.json` e não é refeita enquanto o jogo estiver ligado a ela: quando um pacote nosso
muda, a lista e a ligação saem dali, e as datas do que já foi obtido ficam.

## Tempo de jogo

Vale o maior entre o que o Matrix gravou e o que o Xbox tem do mesmo jogo, nunca a soma: enquanto
se joga, o Matrix avisa o Xbox, e os mesmos minutos podem estar nos dois. Jogo de outro console e
recompilação só têm o do Matrix.

## Riscos

O Millennium modifica o cliente da Steam, e uma atualização dela pode quebrar o Millennium ou o
plugin até saírem versões novas. Os atalhos e as artes continuam funcionando sem eles. Não há
garantia para jogos com proteção contra trapaça.
