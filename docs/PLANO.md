# Vitrine — plano de execução

Uma biblioteca de jogos nativa para Windows: a aparência do
[Omakade](https://github.com/btsouth/omakade), a conta e as conquistas do Xbox,
e um caminho até o pixel sem navegador, sem motor de jogo e sem camada de
interface de propósito geral.

Não há vínculo nenhum com o Hydra. Nenhuma linha, nenhuma dependência, nenhum
processo. As únicas dependências são o `xau-core` (a lógica Xbox, embarcada em
`vendor/`), o `tokio` (para as idas à rede saírem do laço de desenho) e as
ligações do Win32.

## O que já roda

Medido nesta máquina — RTX 5090, monitor de 359 Hz, janela de 2560x1440,
biblioteca de 547 títulos:

| Medida | Valor |
| --- | --- |
| CPU por quadro | mediana 0,154 ms · p95 0,203 ms · pior 0,727 ms |
| Intervalo entre quadros | 2,772 ms — a cadência do painel |
| Chamadas de desenho por quadro | 1 |
| Retângulos por quadro | 1.622 |
| Memória do quadro | 1,3 MB de 8 MB reservados, zero alocação no laço |
| Atlas de fontes | 87,9 ms, uma vez, antes do primeiro quadro |

O número que importa não é a mediana: é o **pior caso de 0,727 ms**. Ele é o
que a pessoa sente, e está setenta vezes abaixo do orçamento de 50 ms que
começou este trabalho.

O custo por quadro depende do tamanho da **janela**, não do tamanho da
biblioteca: só as linhas visíveis viram retângulos. Dobrar a biblioteca não
muda nenhum número da tabela.

## Por que este caminho, e não os outros

Três alternativas sérias foram consideradas. As três são boas; nenhuma é melhor
*para esta interface*.

**Electron com WebGPU.** Foi medido: o custo de processamento por quadro fica
abaixo de 0,05 ms, empatando com o nativo. O que sobra contra ele é a
apresentação — o quadro pronto ainda atravessa o compositor do Chromium e o do
Windows, o que custa de um a dois quadros. Neste monitor, 2,8 a 5,6 ms.

**NoesisGUI.** Um motor de interface em XAML que desenha na placa de vídeo.
Rápido para o que é, e a escolha certa quando a interface precisa ser escrita
por quem faz design. Mas ele traz de volta exatamente o que foi removido: uma
árvore de elementos com passo de layout, propriedades e vínculos por quadro.
Além disso é licenciado comercialmente. Trocar um documento HTML por uma árvore
XAML é trocar de camada, não tirar a camada.

**Vello.** O melhor renderizador vetorial 2D em Rust hoje, e o ápice de fato
para gráfico vetorial de verdade: caminhos arbitrários, traços, recortes e
mistura, resolvidos por computação na placa. O preço dessa generalidade são
vários passos de computação por quadro mais a codificação da cena na CPU —
porque ele precisa aceitar *qualquer* caminho. Esta interface não tem caminho
arbitrário nenhum: são retângulos de canto arredondado, degradês e glifos. Essa
família de formas é resolvida exatamente por uma função de distância num único
shader, numa única chamada de desenho. Especializar ganha aqui pelo mesmo
motivo que perderia numa tela de ilustração vetorial.

A regra que decide: **o ápice não é a ferramenta mais poderosa, é a que não faz
trabalho que esta tela não precisa.**

## Princípios

- **Nada de alocação por quadro.** A memória é reservada uma vez; o quadro
  consome de um bloco linear e o ponteiro volta a zero no fim.
- **Dados em arrays paralelos.** Títulos num array, horas em outro, estados em
  outro. Uma linha de cache trazida é uma linha de cache usada.
- **A geometria fica na placa.** O que muda entre quadros é o vetor de
  instâncias, nunca a malha.
- **Só o que está na janela vira retângulo.** É o que desliga a relação entre
  tamanho da biblioteca e custo do quadro.
- **Uma medição antes de cada decisão.** Toda fase termina com um número
  comparável ao da anterior.

## Fases

### Fase 0 — fundação `concluída`

Janela sem borda, DirectX 12, cadeia de troca `FLIP_DISCARD` com objeto de
espera e latência máxima de um quadro. Alocador de arena por quadro com marca e
reset. Fila circular sem travas entre a thread de entrada e o laço de desenho.
Atlas de glifos rasterizado pelo GDI na abertura.

### Fase 1 — paridade visual com o Omakade `em andamento`

Feito: cabeçalho com marca, abas, busca e conta; faixa de fontes com contagem,
ordenação e releitura; faixa de organização; grade com recorte por linha
visível; cartão com halo de foco, sombra, degradê de capa, escurecimento do pé,
título sobre a capa com quebra em duas linhas, barra de progresso, pílula de
estado, marca de favorito, título e subtítulo abaixo da capa; barra de rolagem.

Falta: modo sofá (a segunda tela do Omakade), tela de detalhe do jogo, teclado
na tela, e a conferência final lado a lado com as capturas de referência.

### Fase 2 — capas reais

Atlas de texturas com compressão BC7, gerado na primeira execução e guardado em
disco. Carga por DirectStorage, do disco para a memória de vídeo sem passar
pela CPU. Enquanto a arte não chega, o degradê derivado do título já preenche o
cartão — que é o comportamento atual.

### Fase 3 — tela de detalhe

A segunda captura de referência: capa grande à esquerda, título, fonte, botões
de ação, faixas de organização, cartões de tempo jogado e conquistas, barra de
progresso e a lista de conquistas com ícone e data.

### Fase 4 — Xbox completo `parcial`

Feito: entrar pela varredura de memória do aplicativo Xbox, ler o perfil, a
lista de títulos, o tempo jogado e a contagem de conquistas por título.

Falta: ícones e descrições das conquistas na tela de detalhe, presença
("jogando agora"), e guardar a sessão entre aberturas para não repetir a
varredura.

### Fase 5 — controle

Leitura de HID na thread de entrada, que hoje existe e está presa a um núcleo
com prioridade de tempo crítico, mas ainda não lê dispositivo nenhum. Foco
espacial sobre os arrays de layout.

### Fase 6 — apresentação

Independent Flip confirmado por telemetria do DXGI, NVIDIA Reflex para impedir
que a CPU corra à frente da placa, e latência ponta a ponta medida contra o
relógio de alta resolução em vez de estimada.

### Fase 7 — empacotamento

Instalador, ícone, associação de janela e abertura no lugar do que o usuário
usa hoje.

## Riscos, ditos na frente

- **Texto é o item mais caro.** O atlas resolve o caso latino. Idioma com
  escrita complexa exigiria moldagem de glifos, que é trabalho de verdade.
- **Acessibilidade.** Leitor de tela não funciona sozinho; teria que ser
  implementado contra a interface de automação do Windows.
- **Redimensionar a janela** ainda não recria a cadeia de troca. Hoje a janela
  nasce do tamanho do monitor e não muda.
- **A varredura de memória do Xbox** depende do aplicativo oficial estar aberto
  e com a conta ativa. Não há caminho alternativo por navegador implementado.

## Toolchain: o que foi medido, e o que a intuição errou

A pergunta era qual configuração de compilação entrega o menor custo. A resposta
não é a que se espera, e por isso está aqui com número em vez de opinião.

O medidor é `--bench-layout`, que roda **só a montagem da tela**, vinte mil
vezes. Isolar importa: o tempo de CPU do laço completo inclui as chamadas ao
DirectX, que atravessam o driver e trazem trinta por cento de ruído entre
execuções idênticas. Comparar gerações de código através desse ruído é
impossível. Isolado, a variação cai para menos de um por cento.

Máquina: Ryzen 7 9800X3D, oito núcleos, 96 MB de cache L3. Tela de 2560x1440,
1622 retângulos por montagem.

| Configuração | Mínimo por montagem | Contra a base |
| --- | --- | --- |
| `x86-64` (base do alvo) | 41,7 µs | referência |
| `x86-64-v2` (SSE4.2) | 58,7 µs | 41% pior |
| `x86-64-v3` (AVX2) | 43,3 µs | 4% pior |
| `x86-64-v4` (AVX-512) | 43,8 µs | 5% pior |
| `native` (znver5) | 45,1 µs | 8% pior |
| PGO | 34,2 µs | 18% melhor |
| **PGO + `x86-64-v3`** | **33,3 µs** | **20% melhor** |
| PGO + `native` | 34,0 µs | 18% melhor |

Três conclusões, e as três contrariam o senso comum:

1. **`target-cpu=native` piora.** Oito por cento sozinho, e continua atrás
   quando somado ao PGO. Também produz binário que pode não abrir em outra
   máquina. É a flag que toda recomendação de "ápice" cita, e aqui ela perde
   duas vezes.
2. **O resultado por nível de instrução não é monótono.** SSE4.2 sai muito pior
   que AVX2, que sai pior que a base. Isso não é escolha de instrução, é
   disposição de código: pequenas mudanças de alinhamento deslocam o cache de
   instruções e o preditor de saltos, e o efeito engole qualquer ganho de
   vetorização.
3. **PGO é o que ganha, e ganha por isso mesmo.** É a única técnica da lista que
   ataca disposição de código diretamente. Esta carga é um percurso de ramos
   previsíveis escrevendo estruturas de 80 bytes; não há aritmética pesada para
   vetorizar. O limite é o cache de instruções, e é dele que o PGO cuida.

O build de produção é `scripts/pgo.sh`. O `cargo build --release` comum entrega
o binário portátil com AVX2, sem o perfil.
