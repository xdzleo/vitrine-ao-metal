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
4. Ligue "Jogos do Matrix na Steam". A gravação espera a Steam fechar, ou use "Gravar agora".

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
| Última sessão e tempo de jogo | histórico do Matrix | igual | igual |
| Descrição, estúdio, distribuidora, série, data | loja; LaunchBox | igual, na língua da Steam | descrição em inglês |
| Conquistas e raridade | repack, emulador, RetroAchievements | igual em aparência | igual em aparência |
| Notícias, comunidade, guias, loja | número da loja | igual | impossível: não existem |
| Um jogador, controle e afins | loja; LaunchBox | igual | o que se sabe |
| Nuvem, cartas, Oficina, família, Remote Play | | impossível: serviço da conta | impossível |
| Link "Suporte", seta ao lado de Jogar | | impossível | impossível |
| Conquistas e horas no perfil, "jogando" para os amigos | | não é feito de propósito | não é feito de propósito |

A cópia pública usada para o logo é `api.steamcmd.net`. O pedido leva só o número do jogo.

## Riscos

O Millennium modifica o cliente da Steam, e uma atualização dela pode quebrar o Millennium ou o
plugin até saírem versões novas. Os atalhos e as artes continuam funcionando sem eles. Não há
garantia para jogos com proteção contra trapaça.
