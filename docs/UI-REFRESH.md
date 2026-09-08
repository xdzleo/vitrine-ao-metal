# Interface para uso com controle

A interface usa Segoe UI, com Arial como alternativa local. O atlas continua
pré-rasterizado: não há download de fontes nem rasterização de letras durante
a navegação. O atlas passou a 4096 × 4096 (16 MiB em R8), para comportar os
tamanhos maiores; isso aumenta a memória reservada, não é uma otimização de memória.

O tema usa fundo azul muito escuro, texto claro e foco lavanda. Foco tem
preenchimento, borda e halo; seleção de filtro tem um preenchimento mais discreto.
O cabeçalho separa ações globais de filtros e busca. Biblioteca, Steam, Xbox e
Catálogo são alcançáveis pelo direcional e por LB/RB. As antigas etiquetas de
ordenação/organização sem ação foram retiradas.

Configurações agrupam Fontes, Real-Debrid, Downloads e Som. O teclado modal
consome a entrada antes da tela de origem: confirmar com MENU não fecha os
ajustes, apagar com X não favorita um jogo atrás dele e navegar não troca a seção.
A linha de símbolos permite caminhos Windows e URLs. A chave digitada é mascarada
na apresentação; isso não altera a forma de armazenamento da credencial.

B retorna da ficha à biblioteca e, na biblioteca, retorna o foco ao conteúdo,
sem encerrar o dashboard. Alt+F4 continua disponível para fechar a janela.
Na ficha, cima/baixo percorrem as conquistas; esquerda/direita escolhem ações.

## Artes e conquistas

Configurações têm navegação discreta à esquerda, ações grandes à direita e
arte original criada no ChatGPT Images. Os botões continuam sendo geometria
interativa, com texto separado da imagem. Originais, briefs e preparação estão
em [assets/console](../assets/console/README.md). A composição continua na mesma
chamada de desenho DX12; as duas texturas estáticas entram em BC7, via
DirectStorage quando disponível. Não há decodificação de PNG a cada abertura.

As conquistas Steam usam o identificador da API para relacionar cada conquista
ao ícone oficial encontrado no esquema local do cliente Steam. Esse esquema
é um cache privado: se estiver ausente ou tiver formato desconhecido, a imagem
fica indisponível; nomes e estados continuam vindo do auxiliar Steam. O leitor
limita tamanho/profundidade e rejeita arquivos truncados. O caminho Xbox mantém
as URLs oficiais já recebidas pelo serviço.

As imagens baixam em lotes de até oito requisições e são convertidas para o
cache existente. Cada lote avisa a tela; respostas Steam e uploads pendentes
também provocam redesenho. Reabrir uma ficha associa novamente os ícones que já
estão residentes. Os totais da ficha Steam são derivados da lista recebida.

A rasterização GDI agora também recorta cada glifo à sua célula do atlas,
evitando que uma fonte substituta contamine letras de outra prateleira.

## Conferência

As capturas da implementação ficam em `artifacts/ui-refresh`, ignorado pelo git.
`--ui-size 1280x720 --shot arquivo.bmp` permite conferir um tamanho específico
sem alterar o monitor. O parâmetro só se aplica a capturas; o modo normal
continua sendo a tela inteira do monitor.

A fila usada nas capturas de downloads é sintética (`--fila-falsa`); as capturas
não demonstram uma transferência real. A biblioteca mostrada vem dos jogos
Steam detectados nesta máquina.

Conferência desta revisão, em 7/9/2026:

- Capturas do aplicativo em 1280×720, 1920×1080 e 2560×1440; ajustes,
  teclado modal e ficha com ícones reais de Hollow Knight (63 conquistas).
- Na janela real: abrir ajustes, mudar para Real-Debrid, escolher a segunda
  ação, abrir o teclado e cancelar preservando a seção e o foco. Esses passos
  usaram as teclas equivalentes às ações do controle; não medem um controle físico.
- 160 testes automatizados passaram. A autenticação Real-Debrid e um download
  real não foram executados como parte desta revisão visual.
- Última captura dos ajustes, 120 quadros a 2560×1440: CPU por quadro mediana
  0,086 ms, p95 0,159 ms, pior 3,651 ms. Uma chamada de desenho por quadro.
  Arte estática residente em 3,4 ms; abertura total até o primeiro quadro 513,9 ms.
- Ficha com conquistas, 1.000 quadros: mediana CPU 0,118 ms, p95 1,095 ms,
  pior 4,091 ms. Inclui a chegada assíncrona da lista/imagens. Esses números
  são amostras locais, não um comparativo controlado antes/depois nem latência
  controle-até-fóton. Não provam superioridade universal sobre outros consoles.

Uploads e associação das imagens agora antecedem a montagem da geometria.
Isso evita deixar o último lote invisível quando a interface volta ao repouso.

Referências consultadas:

- [Xbox XAG 101: exibição de texto](https://learn.microsoft.com/en-us/xbox/accessibility/xbox-accessibility-guidelines/101).
  Orientação para legibilidade à distância; não alegamos conformidade integral
  ou certificação de acessibilidade.
- [Microsoft: sincronizar GDI antes de acessar os pixels](https://devblogs.microsoft.com/oldnewthing/20100923-00/?p=12773).
  A geração do atlas agora finaliza o lote GDI antes de copiar o DIB para a CPU.

## Perfil Xbox, marca e biblioteca instalada — 8/9/2026

O novo emblema criado com ChatGPT Images substitui o V. O ICO com sete tamanhos
é incorporado ao EXE e usado pela janela; o cabeçalho usa uma textura BC7 de
16 KiB residente. O recurso RT_GROUP_ICON 101 foi conferido no executável.

A integração foi comparada ao código local de `xdzleo/Hydra-xbox-steam`,
especialmente `native/hydra-xbox-sidecar/src/routes.rs`. O perfil usa o contrato
peoplehub, associa os campos ao XUID correto e preserva valores quando uma
resposta parcial omite algum campo. A foto tem prioridade sobre as capas do
catálogo e aparece no cabeçalho, junto da gamertag e do gamerscore em duas linhas.
O perfil real foi exibido na janela durante a conferência; nenhum desbloqueio
de conquista foi executado para testar esta revisão.

A ficha consulta as conquistas do título primeiro, com o índice global como
alternativa. Respostas só atualizam a ficha do jogo e da loja correspondentes.
A lista não fica limitada às primeiras 64 imagens. A conexão do perfil usa as
contagens do resumo dos jogos; não precisa carregar todas as conquistas da conta.

A biblioteca principal e as abas de loja mostram instalações. O histórico Xbox
serve como referência para conquistas e presença; não basta para criar um cartão.
Os pacotes Xbox precisam estar registrados para o usuário Windows, ter pasta
presente e fornecer um AUMID de abertura. Esse AUMID substitui a suposição `!App`.
Falha ou ambiguidade na detecção não adiciona uma instalação fictícia. Esta
detecção cobre pacotes encontrados pelo PFN da API Xbox; não é um scanner
universal de todas as lojas ou executáveis sem registro.

O catálogo é acessível na sua própria aba. Jogos de exemplo são restritos à
bancada explícita `--games` com captura ou rolagem de benchmark. Manifestos Steam
sem pasta e marcadores locais que apontam para instaladores, arquivos compactados
ou arquivos ausentes não entram como jogos instalados. Atualizações Xbox e de
catálogo preservam os alvos, favoritos e capas das instalações já detectadas.

Referência da consulta local:
[Microsoft: API de pacotes instalados](https://learn.microsoft.com/en-us/windows/win32/appxpkg/functions).

Validação automatizada desta etapa: 168 testes em release passaram. Os novos
casos cobrem preservação do perfil por XUID, leitura de recompensas e ícones,
histórico Xbox sem instalação, preservação dos jogos Steam e catálogo fora da
biblioteca. O teste dos manifestos Steam também remove a pasta do jogo e verifica
que o manifesto restante não é aceito. Alt+F4 voltou a ser tratado pelo Windows,
em vez de abrir os ajustes como F4.
