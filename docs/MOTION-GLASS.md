# Movimento

> O material mudou em dezembro de 2026: saiu o vidro, entrou o metal que esquenta. Cor,
> foco e forma estão em [DESIGN.md](../DESIGN.md). As regras de movimento daqui continuam
> valendo; onde se lê "lente", "luz", "cápsula" ou "aro", é a descrição do visual antigo.

A estrutura vem do console: trilho de categorias, foco que desliza, tipo
grande, ícones planos, tudo alcançável pelo direcional.

Cobertura: Configurações, Configurações do console, Home, menu rápido,
energia/confirmação, desempenho, teclado na tela, grade da biblioteca e a
troca entre telas.

## A regra do movimento

A entrada muda o estado no quadro em que chega, exatamente como antes. O
movimento só decide por onde os pixels passam até lá. Nenhuma ação espera uma
animação terminar, nenhum tratador lê valor animado, e segurar o direcional
anda na velocidade da repetição, não na da animação.

- **Curva exponencial, não mola.** O primeiro quadro é o maior passo. Uma mola
  criticamente amortecida parte com velocidade zero, e o primeiro quadro quase
  não mexe — latência percebida sem motivo. A exponencial também é
  reapontável: trocar o alvo no meio não tem salto nem velocidade guardada.
- **Quadro de acordar limitado a 1/60 s.** Depois do repouso, o primeiro quadro
  já percorre ~43% do caminho do foco, nunca 0% e nunca 100%.
- **Repouso exato.** Cada canal encaixa no alvo abaixo de um limiar e para de
  pedir quadros. O laço volta a dormir no quadro seguinte.
- **Sem animação ociosa.** Nada pulsa, nada respira. As luzes do fundo só se
  deslocam enquanto o foco anda.
- **Desenho no lugar final.** As funções de desenho montam a tela parada; o
  movimento empurra blocos inteiros depois (`QuadList::shift_fade`,
  `scale_from`). As letras nunca são ampliadas, só reposicionadas: um glifo
  ampliado do atlas ficaria borrado no cartão em foco.

| Canal | Valor |
|---|---|
| Foco (lente, trilho, abas, linhas) | 1 − e^(−34·dt); 43% no primeiro quadro de 60 Hz, 95% em 88 ms |
| Cor e ênfase | 1 − e^(−40·dt) |
| Rolagem (grade, listas) | 1 − e^(−24·dt) |
| Alternador | 1 − e^(−30·dt) |
| Entrada de tela | 200 ms, ease-out exponencial |
| Entrada do conteúdo da categoria | 170 ms por bloco, 26 ms entre blocos |
| Confirmar (afundar e voltar) | 160 ms |
| Teclado subindo | 180 ms |

### Onde aparece

- **Configurações.** A lente desliza no trilho e nas opções; a cor da
  categoria atravessa o fundo junto com ela (a mistura das duas vizinhas sob o
  foco fracionário, sem estado extra). Trocar de categoria faz o conteúdo
  entrar em blocos escalonados, no sentido da troca. Alternadores deslizam o
  pino; a escolha única acende. A legenda vira junto com a coluna.
- **Configurações do console.** Lente nas abas e nas linhas. A lista rola de
  verdade: o começo da janela é fracionário durante o deslize e uma faixa de
  recorte esconde o que passa da borda.
- **Home.** Lente no menu, destaque que acende o aro, cartões que se erguem
  6% em foco. Menu rápido com rolagem real recortada e lente.
- **Biblioteca.** Rolagem suave da grade; o foco acende no cartão novo
  enquanto apaga no anterior, e o cartão em foco cresce 4%.
- **Teclado.** A tecla em foco é uma lente que desliza entre as teclas.

## O vidro, sem desfoque (até a 1.19.11)

Desfoque e refração exigem ler a imagem já desenhada — um segundo passo de
tela inteira por quadro. A leitura de vidro sai de dois modos novos no mesmo
pixel shader, na mesma chamada de desenho:

- `GLOW` (12): luz difusa elíptica, sem borda. É o fundo ambiente e o halo do
  foco — o efeito de desfoque sem passo de desfoque.
- `GLASS` (11): corpo translúcido, reflexo especular no alto e um aro de luz
  que acende em cima e some embaixo.

A luz da categoria é desenhada *atrás* das lâminas: é ela que faz o vidro
parecer vidro. Não há textura nova, nem alvo intermediário, nem rasterização
durante a navegação. O material compartilhado fica em `src/glass.rs`.

## Faixa de recorte por tela

O recorte vertical que antes servia só à grade passou a ser decidido por quem
desenha (`QuadList::set_clip_band`). A grade usa a faixa dela; a lista do
painel do sistema e o menu rápido usam a sua. Continua sendo um par de
constantes por quadro aplicado no vertex shader.

## Acessibilidade e reprodutibilidade

- Com **Mostrar animações** desligado no Windows
  (`SPI_GETCLIENTAREAANIMATION`), todos os canais encaixam no ato.
- Capturas (`--shot`), bancadas (`--frames`) e testes de console desenham sem
  movimento, porque comparam quadros. `VITRINE_MOTION=1` liga mesmo assim;
  `VITRINE_MOTION=0` desliga sempre.

## Verificação

`motion.rs` tem testes para: primeiro quadro como maior passo e passos sempre
decrescentes; repouso exato; assentamento abaixo de 320 ms a 60, 144 e 360 Hz;
reapontar no meio sem salto; canais intocados desenhando o alvo; movimento
reduzido sem pedir quadros; e nenhuma tela em repouso pedindo quadro.

`--bench-settings N` agora também mede, em 4K, o passo dos canais e a montagem
da tela com o movimento sempre a caminho.

### Medição desta versão — 20/10/2026

`--bench-settings 3000`, executável de produção, 3840×2160, sem PGO:

- Montagem das nove categorias em repouso: medianas de 13,7 a 15,6 µs, de
  408 a 496 instâncias. A medição anterior do projeto nesta bancada era de
  13,7 a 15,7 µs: o vidro e a luz difusa não mudaram o custo.
- Passo de todos os canais de movimento: mediana 0,1 µs, p95 0,2 µs.
- Montagem com o movimento sempre a caminho: mediana 14,6 µs, p95 16,2 µs.

São amostras de CPU desta máquina. Não medem GPU, polling do controle nem
resposta física do monitor. O repouso (laço dormindo depois que o movimento
encaixa) está coberto por teste unitário; nesta revisão não foi refeita a
medição de `--idle` em janela real.

## Biblioteca, Catálogo e ficha do jogo

Também no vidro:

- **Cabeçalho e abas:** os botões viram cápsulas e a busca, uma cápsula com
  lupa. As abas de fonte formam uma barra com a lente na aba aberta, e cada
  aba acende o fundo com a sua cor (Biblioteca lavanda, Steam azul, Xbox
  verde, Catálogo ciano, Clássicos laranja). O rodapé é uma cápsula.
- **Cartão:** a capa é o cartão, com luz difusa por baixo, aro de vidro e a
  luz da aba no foco. O título aparece uma vez só, embaixo; sobre a capa,
  apenas quando não há arte.
- **Ficha:** a arte do jogo de ponta a ponta sob vidro escuro, a capa com aro
  e luz, uma pílula da loja e os botões em cápsula. As opções de download são
  lâminas com a lente na escolhida e uma pílula do caminho; estatísticas e
  conquistas também ficam em vidro.

As posições usadas pela navegação (`grid_of`, a ordem do cabeçalho e as
abas) não mudaram.

### Ficha com informações de loja

A ficha mostra o que o Hydra mostra de um jogo, a partir das APIs públicas da
loja Steam: `appdetails` em português e `appreviews`, sem chave.

- Uma linha de contexto: **ano · desenvolvedora · gêneros**.
- Selos: a loja, a nota **Metacritic** num quadrado com a cor da faixa
  (verde ≥ 75, amarelo ≥ 50, vermelho), as **avaliações da Steam** (rótulo,
  porcentagem positiva e total) e o suporte a **controle**.
- A descrição curta em até três linhas, com reticências quando corta.
- Botões novos: o principal grande, com ícone e a cor da loja; os outros são
  cápsulas de vidro com ícone. A ordem continua a de `DetailAction::visible`.
- Para jogos do catálogo, a faixa **Lançamento · Desenvolvedora ·
  Distribuidora**; para os instalados, tempo de jogo, conquistas e conclusão.

O identificador da Steam vem do casamento do catálogo ou do próprio jogo Steam
instalado; sem casamento, a ficha não inventa dado. As respostas ficam em
`%LOCALAPPDATA%\Vitrine\detalhes\{appid}.json` por uma semana, e o pedido roda
numa linha própria. Antes ele esperava atrás do lote de capas do catálogo, e
a ficha ficava em "Buscando informações…".

### Ficha em palco (arte de fundo)

A ficha agora abre como uma página de console: a arte larga do jogo ocupa o
topo e o texto fica sobre ela, à esquerda.

- A arte é o `library_hero.jpg` público da Steam (1920×620), baixada uma vez,
  reduzida para 1536×496 e gravada em BC7 em
  `%LOCALAPPDATA%\Vitrine\heroes`. Ela vai para uma textura própria (`t8`),
  desenhada pelo modo `HERO` (13) do mesmo shader: continua um único draw. Sem
  arte, a ficha usa a capa.
- O escurecimento é chapado até 22% da largura e vira uma rampa até 46%. A
  borda fica num pixel inteiro, senão aparecia uma linha vertical.
- A ordem da leitura: sobretítulo (desenvolvedora · ano), título grande,
  gêneros, nota Metacritic e avaliações, a frase curta da loja e o estado
  ("Na sua biblioteca" ou "N opções em M fontes").
- Botões: o principal é sólido e claro com texto escuro; o secundário é só
  contorno. O foco é um anel branco, sem brilho colorido.
- Abas com LB/RB: **Visão geral** e **Conquistas**. A visão geral já traz as
  conquistas num cartão largo: placar, os ícones (as obtidas primeiro, as
  outras apagadas) e a barra de progresso. No catálogo são os destaques da
  loja Steam (`achievements.highlighted` do `appdetails`), acesos.

### Menu de download

Como no Hydra, o "Baixar" de um jogo do catálogo abre um menu sobre a ficha,
em vez de baixar direto:

- **Versão**: todas as opções de todas as fontes, com monograma da fonte,
  nome do repack, tamanho, data e por onde aquela versão vai baixar.
- **Baixar por**: Real-Debrid ou o caminho sem conta (torrent no motor
  embutido, download direto, ou navegador quando nada mais serve).
  Esquerda/LB escolhe o Real-Debrid, direita/RB o outro. Sem conta, ou com um
  link que ele não abre, o Real-Debrid aparece apagado e diz por quê.
- **A** põe na fila (`Command::EnfileirarPor`); **B** fecha e fica na ficha.

Pelo Real-Debrid, ele vai para o primeiro degrau e os outros ficam de reserva.
Sem ele, ele sai da lista: o link não passa pela conta
(`queue::degraus_por`). A escolha fica gravada na tarefa.

Movimento: a ficha recua para 97,5% e escurece. O menu sobe 28 px, cresce
de 96,5% e acende em 0,24 s (`out_expo`); some em 0,12 s. A placa de foco
desliza entre as versões e o seletor do caminho desliza entre os dois lados.
Nada disso segura a entrada: o estado muda no quadro do toque.

Os ícones das conquistas e os detalhes da loja vão por uma linha própria. Na
linha das fontes, eles esperavam atrás das capas do catálogo, e a ficha ficava
com a marca provisória.

## Molas e o laboratório de movimento — 6/11/2026

O que anda (lentes, anéis, listas, abas, rolagem) passou a ser **mola** criticamente
amortecida (`Mola`), como nos sistemas da Apple: parte do embalo, acelera e freia suave,
e trocar o alvo no meio guarda a velocidade. A cor e o brilho continuam exponenciais
(`Follow`): eles confirmam o toque no quadro em que ele chega.

- Foco: `FOCUS_RATE` 18 (meio caminho ~100 ms, pousado ~330 ms, sem quique).
- Rolagem da grade: `GRID_SPRING` 16. Listas: `SCROLL_RATE` 15.
- Troca de aba da Biblioteca: a grade desliza do lado da aba nova (`TAB_SLIDE`).
- Abrir a ficha: a página nasce da capa (90% → 100%, com um clarão curto no toque).
- Arte de fundo: a do jogo anterior some (`HERO_OUT`) e a nova acende (`HERO_SWAP`),
  cada uma na sua vaga do vetor; uma vaga reaproveitada sai na hora.

### Testar o movimento sem compilar

    python -I scripts/motion_lab.py                     # medidas, contrato e protótipo
    python -I scripts/motion_lab.py --set FOCUS_RATE=22 # experimentar um valor

O laboratório lê as constantes de `src/motion.rs` e roda as mesmas equações do app.
Sai com código 1 se o contrato quebrar: sem quique (> 0,5%), sem tranco (nenhum quadro de
60 Hz anda mais que 20% de uma casa), meio caminho entre 60 e 140 ms, pousado antes de
420 ms, embalo guardado com o direcional seguro e repouso exato. Gera
`artifacts/motion-lab/index.html` com as curvas e um protótipo interativo (lente líquida,
anel da grade, deslize de aba, ficha nascendo da capa) com os mesmos números.
