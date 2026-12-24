# Capas dos Clássicos instalados

Desde 1.8.4, atualizar a biblioteca também procura a arte dos jogos encontrados
no disco. Não adiciona jogos possuídos na conta nem procura remasterizações pelo
nome na Steam. Não altera os arquivos do jogo, seus favoritos ou seu alvo de
execução.

## Onde a arte é encontrada

| Plataforma | Origem |
|---|---|
| Xbox 360 | Title ID do XEX, do executável dentro da ISO XGD2/XGD3 ou do cabeçalho GOD; capa exata no XboxUnity |
| PlayStation 3 | `cover.png`, `cover.jpg` ou `ICON0.PNG` na pasta que contém `USRDIR` |
| Todas as cinco plataformas | Imagem com o mesmo nome do arquivo, como `Jogo.cover.png`, `Jogo.cover.jpg`, `Jogo.png` ou `Jogo.jpg` |

JPEG também aceita `.jpeg`. No Xbox 360 extraído, `cover.png`/`cover.jpg` junto
de `default.xex` têm prioridade sobre a busca online. Uma `cover.jpg` genérica
num diretório com várias ROMs **não** é aplicada a todas elas.

No controle: **Configurações → Clássicos → Configurar Clássicos → Atualizar
biblioteca**. A atualização importa novas imagens e detecta substituições pelo
tamanho/data do arquivo, sem reiniciar. Alterações artificiais que preservem
ambos não invalidam o cache. Não há busca por nome para PS1, PS2 ou Switch;
nesses formatos a arte precisa estar ao lado do jogo. PS3 usa seu ícone local
quando não existe capa. Um título sem identificação confiável mantém o cartão
sem arte, em vez de receber uma capa incorreta.

## Caminho nativo

A descoberta lê apenas metadados limitados. A consulta HTTP, o WIC e a compressão
BC7 trabalham no serviço de fontes. O renderizador recebe uma chave e uma fatia
da textura existente. O cache 512×768 ocupa 393.216 bytes por capa; o caminho de
leitura DirectStorage e o fallback DX12 existentes continuam disponíveis.

A frente da caixa XboxUnity é recortada da imagem aberta; o logotipo impresso
permanece. A arte é ajustada proporcionalmente com margem opaca quando necessário.
Não estica ícones de PS3 nem corta o título para preencher o cartão. Esse ajuste
é feito uma vez no worker, sem novo efeito ou textura intermediária por quadro.

As chaves das imagens são separadas do URI do emulador. Mudanças de capa não
trocam a identidade do jogo. Imagens já preparadas são reutilizadas na próxima
abertura. Falhas online têm espera de 15 minutos antes de nova tentativa;
nenhuma chave Xbox/Real-Debrid é enviada ao XboxUnity.

Limites: 8 MiB por imagem, 1 MiB de JSON, dimensões até 16.384 por eixo e 64 Mi
pixels; timeout de 20 segundos. Diretório de ISO limitado a 256 KiB, contagem de
opcionais XEX limitada a 4.096, links verificados sem recursão. Arquivo truncado
ou metadado inválido não impede abrir a biblioteca.

## Referências verificadas em 09/09/2026

- [Xenia: execução e cabeçalhos XEX](https://github.com/xenia-project/xenia/blob/master/src/xenia/kernel/util/xex2_info.h).
- [Xenia: contêiner e metadados STFS/SVOD](https://github.com/xenia-project/xenia/blob/master/src/xenia/vfs/devices/stfs_xbox.h).
- [Xenia: diretório XDVDFS](https://github.com/xenia-project/xenia/blob/master/src/xenia/vfs/devices/disc_image_device.cc).
- [Microsoft: escala WIC](https://learn.microsoft.com/en-us/windows/win32/wic/-wic-bitmapsources-howto-scale).
- [XboxUnity](https://xboxunity.net/): `CoverInfo.php?titleid=4D5307E6`
  respondeu com a lista de capas. Seleção prioriza oficial, nota e data.

Offsets foram conferidos nas estruturas públicas; o leitor da Vitrine é uma
implementação independente e limitada à identificação. O comportamento de recorte
foi comparado com a integração XboxUnity do repositório Hydra de referência.
Não há dependência ou execução do Hydra.

## Validação

- Dez novos testes: XEX/GOD/ISO, truncamento, limites, ciclos, arte por arquivo,
  identidade estável, PS3, seleção de capa, cache e WIC. 275 testes Rust passaram.
- `scripts/classics-art-smoke.py` exercita importação e atualização pelos handlers
  reais do controle, com cinco arquivos sintéticos, imagens locais de diagnóstico
  e uma capa pública real do XboxUnity. Exporta a renderização DX12 oculta em 4K.
- Os padrões locais do teste não são capas de jogos nem assets distribuídos.
  Nenhum jogo ou emulador real precisa ser aberto para esse teste.
- A captura revelou um filtro antigo que alterava o destaque com LB/RB, mas
  mantinha a lista anterior até outra ação. Corrigido no mesmo ponto de atualização
  da lista; o teste verifica as fontes dos itens realmente exibidos e a ficha de
  Halo 3, não apenas a cor da aba. Abertura via `--tab` também foi corrigida.

As evidências de execução e o pacote entregue constam no `VALIDATION.json` da
release. Não há medição nova de USB/controle físico/monitor nesta mudança.
