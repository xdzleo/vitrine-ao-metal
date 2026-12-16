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
| Montar a tela (isolado, build com PGO) | mínimo 33,6 µs · mediana 34,5 µs |
| Custo por retângulo | 20,7 ns |
| CPU por quadro (laço completo) | mediana 0,162 ms · p95 0,200 ms |
| Intervalo entre quadros | 2,776 ms — a cadência do painel |
| Atualizações por apresentação | 1,000 — nenhum quadro perdeu a vez |
| Chamadas de desenho por quadro | 1 |
| Retângulos por quadro | 1.622 |
| Memória do quadro | 1,3 MB de 8 MB reservados, zero alocação no laço |
| Atlas de fontes | 18 ms, uma vez, antes do primeiro quadro |

Duas leituras importam mais que a mediana:

- **A razão de 1,000** diz que cada apresentação apareceu numa atualização
  diferente do painel. Ninguém segurou quadro nenhum no caminho.
- **Montar a tela custa 33,6 µs.** O orçamento que começou este trabalho era de
  50 ms. Estamos mil e quinhentas vezes abaixo dele.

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

### Fase 5 — controle `concluída`

Thread dedicada, prioridade de tempo crítico, presa a um núcleo de desempenho
pelos conjuntos de CPU. Dois caminhos de leitura, escolhidos sozinho: HID direto
por `ReadFile` sobreposto para DualSense, Switch Pro e controles de 2,4 GHz; e
XInput com temporizador de alta resolução para os controles de Xbox, que no
Windows não são HID comuns. Cada evento carrega o contador de alta resolução do
instante da leitura.

Falta: foco espacial de verdade sobre os arrays de layout, que hoje é navegação
por linha e coluna.

### Fase 6 — apresentação `parcial`

Feito: a razão entre atualizações do painel e apresentações, que é o efeito que
o modo mudaria, e dá 1,000.

Feito também: o Reflex e a leitura do controle por último (ver "Ler o controle
por último"). Falta a latência ponta a ponta com um controle físico.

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

### Remedido em 2026-11-08 (rustc 1.99.1), e o PGO entrou nas releases

Da 1.10 à 1.13 as releases saíram sem PGO (`"pgo": false` no `BUILD.json`). A tabela
foi refeita com o código de hoje, numa cópia congelada, cada configuração seis
vezes em rodadas alternadas e só com a máquina sem compilação nenhuma. A tela tem
hoje 726 retângulos (eram 1622), por isso os números absolutos são outros.

| Configuração | Mediana por montagem (biblioteca) | Contra a base |
| --- | --- | --- |
| `x86-64-v3` sem PGO (as releases até a 1.13) | 12,3 µs | referência |
| **PGO + `x86-64-v3`** | **10,6 µs** | **−14%** |
| PGO + `x86-64-v4` (AVX-512) | 10,75 µs | −13% |
| PGO + funções alinhadas em 64 bytes | 10,6 µs | −14% (empate) |
| PGO + funções e blocos alinhados | 10,7 µs | −13% |
| PGO + `znver5` | — | o `rustc` caiu com `STATUS_ILLEGAL_INSTRUCTION` neste 9800X3D |

Fora do perfil, a montagem das Configurações: 9,7 µs sem PGO, 8,8 µs com (−9%).
O alinhamento empata e aumenta o executável: não entra. O perfil das releases
agora colhe as duas montagens (`--bench-layout` e `--bench-settings`), e o
`build-installer.py` só marca `"pgo": true` quando o `vitrine.exe` é o mesmo que o
`pgo.sh` gravou em `vitrine.pgo.json`.

## Apresentação: o que dá para provar de dentro do processo

Toda a arquitetura daqui aposta em Independent Flip. A janela é sem borda e do
tamanho da saída, a cadeia de troca é por virada, o formato casa, e a latência
máxima é de um quadro com objeto de espera. Quando o Windows aceita, ele desliga
a composição da área de trabalho para aquela saída e o driver troca o ponteiro
de varredura direto.

**Não existe API em processo que devolva o nome do modo** para uma cadeia de
troca de janela comum. Isto foi testado, não suposto: `IDXGISwapChainMedia`, que
tem o campo `CompositionMode`, só existe em cadeia de composição — nesta aqui o
`QueryInterface` devolve "interface não suportada". O nome do modo vem do
PresentMon, que lê os eventos do núcleo gráfico de fora do processo.

O que dá para provar de dentro é o **efeito**, que no fim é o que importa. Se
cada apresentação apareceu numa atualização diferente do painel, ninguém segurou
quadro nenhum — e segurar é a única coisa que o modo mudaria.
`GetFrameStatistics` dá os dois contadores, e a diferença entre duas amostras dá
a razão. Medido em janela de 1140 apresentações: **1,000**.

O contador de atualizações é da máquina inteira e já vale milhões quando o
programa abre; só a diferença entre duas amostras significa alguma coisa. Ler o
valor absoluto daria uma razão de oito mil, que foi exatamente o erro cometido na
primeira tentativa.

## Memória: páginas grandes, e por que não mudam nada aqui

A arena tenta primeiro páginas grandes de 2 MB, e cai para páginas comuns de
4 KB quando o sistema recusa. Os dois caminhos estão implementados, e qual valeu
aparece na saída do `--bench-layout`.

Na prática **cai sempre para o caminho comum**, e isso não é defeito: páginas
grandes exigem o privilégio de travar memória, que nenhuma conta do Windows tem
por padrão. É concedido em Diretiva de Segurança Local, em "Bloquear páginas na
memória", e depois exige sair e entrar na sessão. O programa tenta ligar o
privilégio no próprio token, o que só funciona se a política já o concedeu.

**E não mudaria nada mesmo concedido.** O argumento das páginas grandes é
pressão na tabela de tradução de endereços do processador. O pico da arena é de
1,3 MB, que são cerca de 320 páginas de 4 KB. A tabela de segundo nível de um
Zen 5 guarda alguns milhares de entradas. Usamos menos de dez por cento dela.
Não há pressão para aliviar, e o número que sairia seria o mesmo.

O caminho comum já compromete o bloco inteiro na abertura, o que é a garantia
que de fato importa: nenhuma página é buscada em disco no meio de um quadro.

## Entrada: prender a thread pela via certa

`SetThreadAffinityMask` com um número fixo de núcleo é uma ordem, não um pedido.
Ela sobrepõe o escalonador, e num processador híbrido o núcleo escolhido às
cegas pode ser de eficiência — o contrário do que se quer para uma thread que
acorda mil vezes por segundo. Pior: o mesmo número de núcleo significa coisas
diferentes em máquinas diferentes.

Os conjuntos de CPU são a via moderna. O sistema descreve cada processador
lógico com uma classe de eficiência, e escolher a mais alta acerta tanto no
híbrido quanto no homogêneo. `SetThreadSelectedCpuSets` é preferência que o
escalonador respeita, não amarra que ele obedece mesmo quando é ruim.

Nesta máquina o ganho é zero, porque os oito núcleos do 9800X3D são idênticos.
A troca vale pela portabilidade: num Intel híbrido a máscara fixa erraria.

## O que foi tentado e NÃO entrou, com o número

| Técnica | Veredito | Por quê |
| --- | --- | --- |
| `target-cpu=native` | rejeitada | 8% mais lenta, e binário não portátil |
| `target-cpu=x86-64-v4` (AVX-512) | rejeitada | 5% mais lenta que a base |
| Páginas grandes de 2 MB | implementada, inativa | privilégio ausente, e o percurso de 1,3 MB não pressiona a tabela de tradução |
| `IDXGISwapChainMedia` | impossível | interface não existe em cadeia de janela |
| Máscara fixa de afinidade | trocada | conjuntos de CPU acertam no híbrido |

## Reflex: ligado, medido, e sem ganho — com o número que prova

O `nvapi64.dll` já vem com o driver, e a NvAPI expõe as funções por um número
numa tabela em vez de por nome. Carregar em tempo de execução evita SDK baixado
e não quebra em máquina AMD.

**Dois erros que custaram medições, e os dois eram silenciosos:**

1. **`NvBool` é um byte, não quatro.** Declarar os booleanos como inteiros de 32
   bits dá uma estrutura de 56 bytes onde o driver espera 44, e a chamada volta
   com `-9`, "versão de estrutura incompatível". O Reflex simplesmente não liga,
   sem nada quebrar.
2. **Os carimbos do relatório vêm em microssegundos, não em ciclos do contador.**
   A primeira conversão dividiu pela frequência do contador e reportou tudo dez
   vezes menor. A correção não foi supor: o relatório traz um campo que já vem em
   microssegundos por definição, e comparar a diferença dos carimbos contra ele
   resolveu a dúvida com o próprio dado. O programa faz essa calibração toda vez
   e imprime o fator.

**O que o driver reporta**, com todas as marcações aceitas e nenhuma recusada:

| Etapa | Mediana |
| --- | --- |
| Do início do quadro até a placa terminar | 2,696 ms |
| Driver | 0,135 ms |
| Fila do sistema | 0,027 ms |
| Placa desenhando | 0,001 ms |

**O Reflex não ganha nada aqui, e a tabela é a prova.** Ele existe para impedir
a CPU de correr à frente da placa. Com a placa desenhando em um microssegundo e
a fila do sistema em vinte e sete, não há nada para segurar: o caminho já estava
no piso antes dele. Fica ligado porque não custa e porque o relatório é a única
régua de silício disponível.

O trecho "do início do quadro" é quase todo espera pelo painel, não custo. Do
nosso lado o mesmo trecho mede pouco mais de um décimo de milissegundo. A
diferença é orçamento deliberadamente não usado.

## Ler o controle por último: a ideia do Reflex 2 numa tela 2D

A seção acima estava certa sobre a fila e errada sobre a conclusão. O Reflex
dormia na hora certa, mas o laço lia o controle ANTES de ele dormir: um botão
apertado durante a espera só entrava no quadro seguinte. Agora a espera vem
primeiro e a leitura depois (`src/ritmo.rs`).

Do botão até a imagem na tela, com a tela em movimento (`--bench-entrada`,
PresentMon, 4K a 360 Hz, RTX 5090):

| Caminho (imagem direta à tela, 3 rodadas de cada) | Média | Pior |
| --- | --- | --- |
| Ler antes de esperar (até a 1.19.12) | 4,45 a 4,94 ms | 6,5 a 14,9 ms |
| Ler depois de esperar | 2,02 a 2,24 ms | 3,6 a 4,6 ms |

Às vezes o caminho antigo ainda entrava num estado ruim, com cerca de 12 ms e
10% dos quadros atrasados; o novo não entrou em nenhuma rodada. A causa desse
estado não foi investigada. Os toques são simulados: o controle e o Bluetooth
ficam fora da conta.

Com a tela parada nada muda: o botão acorda o laço e o quadro sai na hora.

**Quem segura o quadro depende do caminho até a tela.** Direto à tela com
G-Sync, o Reflex mantém 327 quadros por segundo e a cadeia já está livre quando
ele devolve: basta ler depois. Com outra janela por cima, o compositor do
Windows entra, a cadeia é que segura, e aí `ritmo` dorme a folga até logo antes
da próxima atualização, com uma margem que cresce sozinha se quadros se perdem.

**Três armadilhas, todas medidas:**

1. O relógio de alta resolução do Windows acorda até 0,85 ms atrasado. Com 250
   us de giro no fim, esse era o motivo de quase todo quadro perdido; com 800,
   sumiu.
2. A espera nova lê as mensagens da janela uma segunda vez, e o quadro recolhia
   junto os avisos que são do começo do laço ("outra janela tomou a frente").
   Eles se perdiam, e a Tungsten deixava de retomar o foco. Ver `colher`.
3. `GetFrameStatistics` responde "certo" com tudo zerado nesta máquina. O
   instante da atualização vem da própria cadeia.

**A DLL do Reflex 2 (`nvngx_latewarp.dll`) não entra, por dois motivos.** A
NVIDIA ainda não a distribui: o SDK público (Streamline 2.14.16) não a traz, e a
página dela só tem inscrição para aviso. E ela não teria o que fazer: o Frame
Warp desloca a imagem pronta conforme a câmera girou, usando profundidade e
matrizes de câmera. Aqui não há câmera, e ele não adianta o efeito de um botão.

## As listas, os preços e as conquistas retrô: de onde vem cada coisa

- **Ordem e listas** (`src/listas.rs`): avaliações e datas da loja da Steam, em lotes de 150; as
  notas do Metacritic, casadas por nome e ano; os 100 mais jogados do momento. Uma thread guarda em
  `listas/` e entrega um retrato pronto: o laço não toca a rede nem o disco.
- **Preços** (`src/precos.rs`): só do que está na tela, porque mudam todo dia. Valem seis horas ou
  até a promoção acabar. A "melhor opção" da Steam não serve (no RDR2 é o pacote com o RDR1), nem a
  mais barata (o "Friend's Pass" do It Takes Two custa zero): vale o pacote com o nome do jogo, ou
  uma edição dele mais barata.
- **Um cartão, vários consoles**: as fontes se juntam num cartão só, e uma versão de Switch bastava
  para ele sair do Catálogo. `Entry::tem_pc` olha todas as opções.
- **Conquistas retrô** (`src/conquistas_retro.rs`): a lista de jogos do RetroAchievements é aberta,
  a de conquistas pede conta. Falha de rede nunca é guardada como "não tem".

## As cinco recomendações de pipeline, uma a uma

Uma lista de "pipeline definitivo" foi trazida para conferência. Quatro itens
não mudam nada aqui, e um foi testado e empatou.

| Recomendação | Situação | Evidência |
| --- | --- | --- |
| IR-PGO em vez de PGO de frontend | **já é** | `-Cprofile-generate` do rustc instrumenta no nível de representação intermediária; não existe a variante de frontend |
| CSPGO por cima do PGO | **indisponível** | `rustc -C help` lista só `profile-generate` e `profile-use`; não há flag de perfil sensível a contexto |
| ThinLTO ou LTO completo | **já é, e o melhor dos dois** | o perfil de publicação usa `lto = "fat"`, que é o completo; ThinLTO é a troca por tempo de compilação |
| BOLT por cima de tudo | **impossível no Windows** | o BOLT trabalha sobre binário ELF; PE/COFF não é suportado |
| znver5 + AVX2, evitando AVX-512 | **testado, empata** | 33,40 µs contra 33,40 µs do `x86-64-v3`; o AVX2 genérico ganha por rodar em qualquer máquina |

A parte da recomendação sobre evitar AVX-512 no Zen 5 **está certa e foi
confirmada aqui**: `x86-64-v4` mede 43,8 µs contra 43,3 µs do AVX2, e `native`
mede 45,1 µs. Só que a conclusão prática é outra: não é preciso desligar o
AVX-512 do znver5, basta usar AVX2 e pronto, porque o resultado é o mesmo e o
binário roda em todo lugar.

## Capas: do arquivo ao pixel

O caminho completo é decodificar, reduzir, comprimir, guardar em disco, subir
para a placa e amostrar no shader. Cada etapa foi escolhida por um motivo, e
todas foram medidas.

**Decodificar e reduzir pelo WIC do Windows.** O sistema já traz o decodificador
que lê JPEG, PNG, WebP e HEIF, e um redimensionador bicúbico de alta qualidade.
É o mesmo código que o Explorer usa para desenhar miniatura. Trazer uma
biblioteca seria adicionar dependência para fazer pior o que o sistema já faz
bem. Custa 4,8 ms por capa.

**Comprimir em BC7, modo 6.** Quinhentas capas a 512x768 em quatro bytes por
pixel são 860 MB de memória de vídeo; em BC7 são 215 MB, e a placa descomprime
no próprio hardware de amostragem. Não é otimização: sem isso a grade não cabe.

BC1 custaria metade, mas trabalha com endpoints de 5-6-5 bits e quatro níveis de
interpolação, o que vira faixa visível em céu e metal — exatamente o que arte de
capa tem. O BC7 tem endpoints de sete bits e dezesseis níveis.

O codificador implementa só o modo 6, de subconjunto único. **A decisão está
medida: 49,6 dB no pior caso e 51,5 na mediana**, contra o limiar de 40 dB onde
a perda deixa de ser perceptível em conteúdo fotográfico. Implementar os modos
de dois e três subconjuntos ganharia em bloco com duas cores bem separadas, como
borda de logotipo, e o número diz que não é preciso.

A escolha dos extremos de cada bloco usa a direção de maior variação, achada por
iteração de potência sobre a matriz de covariância, e não a caixa envolvente.
Num degradê diagonal a caixa devolve os cantos do cubo de cor, e a reta entre
eles passa longe de onde o degradê de fato anda.

**Paralelizar a compressão.** É a única parte do programa onde o trabalho é
grande, independente entre itens e limitado por processador. Medido: 5,7 vezes
mais rápido dividindo pelos oito núcleos, ou 4,8 ms por capa em vez de 27,6.
Uma biblioteca de quinhentos títulos sai de quinze segundos para dois e meio.

**Cache em disco, um arquivo por capa.** Um arquivo único com índice seria mais
compacto, mas transformaria qualquer escrita interrompida em cache inteiro
corrompido. A gravação é feita num nome temporário e renomeada, porque renomear
é atômico e escrever não é.

**Vetor de texturas, não atlas.** Cada capa ocupa uma fatia inteira, então não
há empacotamento a resolver nem sangramento entre vizinhas quando a placa filtra
a borda. O recorte de canto arredondado é feito no mesmo shader, pela mesma
função de distância dos cartões — uma máscara separada deixaria a arte quadrada
por baixo do cartão redondo.

**Sobre DirectStorage.** Ele exige uma biblioteca redistribuível junto do
aplicativo, o que contradiz "sem dependência de terceiros", e o ganho dele
aparece em carga de gigabytes com descompressão na placa. Aqui os blocos já
estão em BC7 no disco e são lidos uma vez na abertura. Entra quando a biblioteca
de capas passar de alguns gigabytes, não antes.

## Catálogo: fontes no mesmo formato do Hydra

O formato não foi inventado aqui. Foi lido do tipo do Hydra, para que qualquer
endereço de fonte que já funcione lá funcione aqui sem conversão:

```json
{ "name": "...", "downloads": [
    { "title": "...", "uris": ["..."], "uploadDate": "...", "fileSize": "..." } ] }
```

**A interpretação é tolerante de propósito.** Campo ausente vira vazio em vez de
erro. As fontes são publicadas por pessoas diferentes e nem todas preenchem
tudo; recusar a lista inteira por um campo faltando em um título perderia
milhares de entradas boas por uma ruim. O que é descartado é só o que não dá
para usar: entrada sem título ou sem endereço de download.

**A lista de fontes é um arquivo de texto**, um endereço por linha, que a pessoa
pode abrir no bloco de notas. Linha vazia e linha começando com `#` são
ignoradas, então dá para comentar e desligar uma fonte sem apagá-la. Um formato
binário seria mais arrumado e transformaria "adicionar uma fonte" num problema
que só o programa aberto resolve.

**O JSON cru é guardado, não a estrutura interpretada.** Isso permite mudar a
interpretação depois sem rebaixar nada, e torna o arquivo inspecionável por
qualquer um.

**Os títulos de catálogo entram ao lado dos instalados, não no lugar.** Fonte
própria, aba própria. Misturá-los sem distinção faria "sua biblioteca" mentir.

As fontes se administram em `F4`, nas configurações: `F6` cadastra o endereço
que estiver na área de transferência, `F7` rebaixa tudo, `F8` abre o arquivo da
lista. Digitar endereço com controle é sofrimento; copiar do navegador e apertar
uma tecla é o caminho mais curto entre ter o endereço e a fonte estar
cadastrada.

## Abertura: 195 ms, e onde cada milissegundo está

Medido do instante em que o Windows criou o processo até o primeiro quadro
entregue. A origem é o relógio de criação do processo, e não um cronômetro
iniciado no começo do programa: quando a primeira linha nossa roda, o carregador
já mapeou o executável e inicializou todas as bibliotecas.

| Etapa | Antes | Depois |
| --- | --- | --- |
| Carregador do Windows | 6,7 ms | 6,0 ms |
| Atlas de fontes | 37,0 ms | **0,0 ms** (em paralelo) |
| Adaptador e dispositivo | 127,4 ms | 145,0 ms |
| Cadeia, alvos e capas | 33,0 ms | 29,0 ms |
| Compilar os shaders | 8,4 ms | **0,0 ms** (guardado) |
| Pipeline e comandos | 2,1 ms | 1,5 ms |
| Primeiro quadro | 13,6 ms | 14,0 ms |
| **Total** | **229 ms** | **195 ms** |

**Sub-milissegundo é fisicamente impossível no Windows**, e o motivo está na
tabela. Criar o processo custa seis milissegundos, e inicializar o driver de
vídeo custa cento e quarenta e cinco. Esses cento e quarenta e cinco são código
da NVIDIA carregando e ligando o adaptador; nenhuma escolha de arquitetura nossa
os alcança. Somados, são setenta e sete por cento da abertura e não estão sob
nosso controle.

Os trinta e quatro milissegundos que ERAM nossos foram cortados:

- **O atlas de fontes agora roda em paralelo com o driver.** Rasterizar as
  fontes é GDI puro e não depende do DirectX; inicializar o driver não depende
  das fontes. Fazer os dois em sequência somava dois números que podiam se
  sobrepor. A espera pelo atlas caiu para zero.
- **O bytecode dos shaders é guardado em disco**, com a chave derivada do
  código-fonte deles. Mudar uma linha do shader invalida a cópia sozinho; uma
  chave por versão do programa deixaria a pessoa com o shader velho depois de
  uma edição.

**Sobre DirectStorage:** continua fora, e a razão não mudou. Ele exige uma
biblioteca redistribuível junto do aplicativo, e o ganho dele aparece em carga
de gigabytes com descompressão na placa. Aqui os blocos já estão em BC7 no disco
e a leitura deles nem aparece na tabela acima. Entra quando a biblioteca de
capas passar de alguns gigabytes.

## Peso no sistema: de 17% para 0,3%

A pergunta era quanto o programa custa quando ninguém está mexendo nele. A
resposta inicial foi ruim, e o conserto mudou a arquitetura do laço.

**Um menu de console parado não desenha: ele dorme.** Antes desta mudança, o
laço redesenhava uma tela imóvel a 360 quadros por segundo e custava **17,35% de
um núcleo**, permanentemente, sem nada acontecendo.

A espera é sobre a fila de mensagens da janela **e** sobre um objeto que a
thread de entrada sinaliza. `MsgWaitForMultipleObjectsEx` com
`MWMO_INPUTAVAILABLE` é o único primitivo do Windows que espera os dois sem
corrida entre eles: sem essa bandeira, uma mensagem que chega entre a consulta e
a espera ficaria dormindo até o próximo despertar.

**Dormir não custa latência.** O toque acorda o laço no instante em que chega.
Quem espera acordado não responde mais rápido que quem é acordado.

A ordem dentro do laço decide isso, e errá-la custa caro: o bombeamento de
mensagens já tirou o toque da fila do sistema e o transformou em estado nosso.
Se a espera viesse antes de reavaliar, uma tecla recém-chegada encontraria a
fila vazia e o laço dormiria os cinquenta milissegundos inteiros com o toque na
mão.

**Um achado que só a medição daria:** mesmo dormindo, o programa desenhava cento
e um quadros em dez segundos parado. A causa era o controle. Um analógico parado
não fica parado — ele oscila alguns milésimos, e o driver publica um estado novo
a cada oscilação. O filtro entrou na origem, na thread de entrada: o evento que
não é publicado não atravessa a fila, não acorda o laço e não custa nada. Um
filtro do outro lado já teria pago o despertar.

| Estado | 547 títulos | 5.000 títulos |
| --- | --- | --- |
| Em repouso | **0,31%** de um núcleo | **0,58%** |
| Quadros desenhados em 10 s parado | 3 | 3 |
| Rolando, CPU por quadro | 0,184 ms | 0,196 ms |
| Rolando, peso | 17,4% de um núcleo | 14,3% |
| Retângulos por quadro rolando | 2.775 | 3.132 |

**Nove vezes mais jogos custam seis por cento a mais por quadro.** É a prova do
princípio que orienta o projeto inteiro: o custo acompanha o tamanho da
**janela**, não o da biblioteca, porque só a linha visível vira retângulo.

Os 17% de rolagem são o preço de desenhar 360 vezes por segundo, que é a
cadência do painel. Não é desperdício: é cada atualização do monitor recebendo
quadro novo. A 60 Hz o mesmo trabalho custaria menos de três por cento.

## Pop-in: toda a arte residente antes do primeiro pixel

Subir quatro capas por quadro está certo quando a arte chega aos poucos pela
rede, e errado quando ela já está toda no disco: o resultado é a grade
preenchendo diante da pessoa. Quem abre o programa com o cache pronto tem que
ver a grade pronta.

Agora tudo o que está em disco vira memória de vídeo antes do primeiro quadro.
O envio por partes continua existindo e serve ao outro caso, a arte que chega
depois.

Medido com 1.009 capas, que são 379 MB:

| Etapa | Tempo |
| --- | --- |
| Residência total | **95 ms** |
| Leitura de disco | 69 ms |
| Envio à placa | 26 ms |

Em lotes de sessenta e quatro fatias, com espera pela placa entre eles. Um
buffer intermediário para tudo de uma vez seriam 379 MB reservados; o lote custa
24, e a espera é o que permite reaproveitar o mesmo espaço sem escrever por cima
do que a placa ainda está lendo.

## DirectStorage: a resposta veio do número, e agora é sim

A pergunta era se vale trocar a leitura de disco por DirectStorage. **Antes de
medir eu disse que não**, e o raciocínio era razoável: 69 dos 95 ms eram disco a
5,5 GB/s, já perto do teto sequencial do NVMe, e `BypassIO` devolveria talvez
vinte deles. Não era o que o número dizia.

**O que o número diz, 1009 capas, 387 MB de arte, as duas vias alternadas:**

| cache do Windows | leitura comum | DirectStorage |
|---|---|---|
| frio | 263 ms | **62 ms** |
| quente | 96 ms | **62 ms** |

Frio é o caso que importa — a primeira abertura depois de ligar a máquina — e lá
o corte é de 201 ms, quatro vezes. Quente ele ainda ganha, e ganhar quente é o
resultado que eu não esperava: leitura quente já é cópia da RAM, e o `BypassIO`
recusa de propósito o cache que a estava dando de graça. Ele devolve pelo outro
lado, que é a cópia da CPU deixando de existir.

### O que segurou isso por horas, e é a parte que vale mais que o número

A fila recusava com `0x89240003` e eu chutei campo por campo — capacidades de
128 a 8192, nome nulo e não nulo, largura da prioridade — até parar e escrever
que não sabia. O cabeçalho oficial (`Microsoft.Direct3D.DirectStorage` 1.2.3)
respondeu em dois minutos, e eram **dois campos com a largura errada**:

1. `DSTORAGE_REQUEST_SOURCE_TYPE` é um enum de **64 bits**, não 32. Com 32, o
   campo `Capacity` caía quatro bytes cedo demais e o driver o lia de lixo. Por
   isso *nenhuma* capacidade funcionava: o valor nunca chegava lá.
2. `DSTORAGE_REQUEST_OPTIONS` são **dois** inteiros de 64 bits, não um. Esse nem
   daria erro — daria leitura silenciosamente errada.

Nenhum dos dois aparece para o compilador. Reconstruir cabeçalho de memória é
exatamente o tipo de trabalho onde o erro não se anuncia.

### Três medições que mudaram a resposta depois de ele já funcionar

**A capacidade da fila, que eu tinha escolhido em 2048 sem medir.** Com 128 — o
mínimo da API — as mesmas capas levam 63 ms em vez de 92. A fila se submete
sozinha ao ficar meio cheia, então 128 vagas põem o disco para trabalhar depois
de 64 pedidos em vez de 1024, e o resto do enfileiramento corre com o disco já
ocupado. Doze amostras de cada em ordem rotativa, dispersão de 2 ms. **Intuição
errada: fila maior não é melhor.**

**O buffer de estágio não muda nada**: 4, 32 e 128 MB dão 63, 63 e 64 ms.
Empatado o tempo, fica 4 MB, que reserva menos memória de vídeo.

**Perguntar o tamanho de cada arquivo custou 46 ms** — mais do que ler os 387 MB
inteiros. Mil chamadas a `metadata` são mil aberturas e fechamentos de arquivo.
A extensão do arquivo já respondia a mesma pergunta de graça.

### GDeflate: funciona, é impressionante, e perde aqui

A descompressão por GPU é a parte do DirectStorage que quase ninguém usa, e eu
tinha escrito antes que **não se aplica** ao nosso caso porque BC7 já é dado
comprimido. Estava errado nos dois pontos.

BC7 comprime muito: **378 MB de capas viram 97 MB, 75% menos.** Blocos de arte
de capa se repetem entre vizinhos e é disso que o deflate vive. A volta é byte a
byte igual. A placa descomprime de verdade, no metacomando — forçar para a CPU
custa 150 ms contra 110 da placa.

E mesmo assim perde:

| forma no disco | DirectStorage | sem DirectStorage |
|---|---|---|
| BC7 cru, 387 MB | **62 ms** | 96 ms |
| GDeflate, 97 MB | 110 ms | 1068 ms |

**A razão é o disco ser rápido demais para compensar.** 387 MB em 62 ms são
quase 6 GB/s. Ler 97 MB em vez de 387 economiza no máximo uns 47 ms de disco, e
descomprimir 387 MB de saída custa mais que isso. GDeflate paga quando o disco é
o gargalo; aqui o descompressor é mais lento que o disco.

**Onde ele ganharia, e por isso o código fica inteiro:** num SSD SATA a
550 MB/s, 387 MB levariam 700 ms e 97 MB levariam 180 — os 47 ms viram 520. Num
disco mecânico, mais ainda. `--recomprimir` e `--descomprimir` trocam o cache de
forma nos dois sentidos, a leitura aceita as duas sem configuração, e quem tiver
disco lento mede na própria máquina em vez de herdar esta medição.

### Uma coisa que eu afirmei e estava errada

Eu disse que enfileirar mais pedidos do que a fila comporta trava para sempre, e
escrevi submissão em lotes para consertar. O contrafactual desmentiu: 1009 capas
passam por uma fila de 128 sem travar, e passam **mais rápido** sem os lotes. O
cabeçalho diz por quê — a fila se submete sozinha ao ficar meio cheia, e o
bloqueio que a documentação menciona é contrapressão, não impasse. Os lotes
saíram; a razão ficou escrita.

### A prova de que está certo, e não só rápido

O mesmo quadro sai **byte a byte idêntico** pelas duas vias, e continua idêntico
depois de o cache inteiro ir para GDeflate e voltar. Um `D3D12_BOX` ou um índice
de subrecurso errado apareceria como capa embaralhada, não como erro — e é o
tipo de defeito que uma comparação de quadro pega e um teste de unidade não.

**Uma tentativa anterior de fazer melhor de graça, medida e descartada.** A
ideia era ler as capas numa thread própria, em paralelo com os 145 ms de
inicialização do driver, em que o disco fica parado. Saiu **pior: 122 ms contra
95**. O canal limitado a sessenta e quatro capas só adianta sessenta e quatro, e
cada capa passou a custar uma alocação de 384 KB que o caminho direto não paga.
O código continua em `upload_read`, como recibo.

## Entrar num jogo e voltar

O botão grande da ficha abre **um alvo**, e o alvo é um conceito só para os dois
casos. Num título de catálogo é o endereço magnético. Num jogo do Xbox é
`shell:appsFolder\{pacote}!App`, que é o caminho documentado para abrir um
aplicativo de pacote e o mesmo que o menu Iniciar usa por dentro. Quem age não
precisa saber de qual origem o título veio; precisa saber o que abrir.

Sem alvo, o botão diz que não sabe abrir. Fingir que abriu seria pior que
recusar.

**Sair da frente faz parte de abrir o jogo.** A janela é sem borda e cobre o
monitor inteiro; se continuasse ali, o jogo abriria atrás dela e a pessoa veria
o menu. Minimizar entrega o primeiro plano, e a interface volta quando ela
voltar — a mensagem de ativação da janela acorda o laço e redesenha.

Só para jogo. Um endereço de download vai para outro programa e não toma a tela,
então sumir seria perder o lugar da pessoa por nada.

**O que ainda não existe:** saber que o jogo fechou. Hoje a interface volta
quando a pessoa volta. Detectar o fim de um aplicativo de pacote exige rastrear
o processo por outro caminho, porque quem lança não recebe o identificador dele.
