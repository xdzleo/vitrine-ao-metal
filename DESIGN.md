# O visual da Tungsten

**Metal frio que esquenta onde a pessoa está.** A interface é grafite liso; a brasa do W
da marca aparece só onde há calor de verdade. O que tem cor na tela é o jogo.

O contexto de uso e as antirreferências estão em [PRODUCT.md](PRODUCT.md). O código é a
fonte da verdade: o material mora em `src/glass.rs`, as cores de estado em `src/theme.rs`
e o canto em `QuadList::canto` (`src/layout.rs`).

## Cor

| Papel | Nome | Valor |
|---|---|---|
| Fundo | `INK` | #0D0C0C |
| Chapa em repouso | `CHAPA` | #1B1A18 |
| Chapa por cima de outra | `CHAPA_ALTA` | #282624 |
| Texto / apoio / discreto | `TEXT` / `SOFT` / `FAINT` | #F6F3EE / #C1BBB3 / #948E86 |
| Aberto ou ligado, sem o foco | `MORNO` | #472A12 |
| Foco e ação principal | `BRASA` | #FFA02E |
| Letra por cima da brasa | `TINTA` | #1C0E02 |

- Um destaque só. Não há cor por categoria.
- Verde, amarelo e vermelho são estado: pronto, atenção, perigo.
- As cores do Discord, do WhatsApp e das lojas são delas e ficam no que é delas.

## Foco

O foco muda o preenchimento inteiro e inverte a letra; por isso se lê do sofá sem
depender do matiz. Use `glass::lens(..., calor)` para a chapa e `glass::letra(fria, calor)`
para o que vai por cima: 0 é fria, 0,5 é morna, 1 é incandescente. Um item desativado que
recebe o foco fica só morno. Sobre a arte de um jogo, a moldura faz o papel da chapa.

## Forma

Um canto curto para a casa toda: 10 px, ou 6 px em peças com menos de 46 px (em 1080p).
Redondo, só o que é um círculo de verdade: foto, bolinha. Sem brilho, vidro, sombra
colorida ou cápsula.

## Letra

Tungsten Sans, derivada da Barlow (licença OFL em `assets/console/fontes/OFL.txt`) e
embutida no executável; `montar.py` refaz os arquivos. Pesos: Regular, Medium, SemiBold e
Bold. Frase normal, sem sobretítulo em caixa alta. Nada abaixo de 20 px em 1080p.

O atlas tem 4096 de largura e a altura que os tamanhos da tela pedirem (2048 a 16384).
Um caractere novo precisa entrar no conjunto de `src/text.rs`, senão não aparece.

## Progresso

O progresso esquenta: `glass::filamento` sobe do vermelho escuro ao quase branco. Dentro
de uma linha em foco, use `glass::trilho`, que escurece por cima da brasa.

## Capa sem arte

Cada título ganha uma cor de têmpera do aço (`layout::cover_colors`), sempre a mesma para
o mesmo jogo, com o nome escrito por cima (`library_screen::capa_sem_arte`).

## Movimento

A entrada vale no quadro em que chega e nada se mexe em repouso. As regras estão em
[docs/MOTION-GLASS.md](docs/MOTION-GLASS.md).

## Antes de entregar uma tela

1. Capture em 1280×720, 1920×1080 e 3840×2160 (`--ui-size LxA --shot arquivo.bmp`).
2. Ache o foco em um segundo, de longe. Se houver dois candidatos, um está quente demais.
3. Confira o nome mais longo, a lista vazia e o item desativado em foco.
