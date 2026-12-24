# O visual do Matrix

**Uma matriz de luzes que acende onde a pessoa está.** A interface é preta, puxada para o
verde; a luz aparece só no foco, no que está ligado e no que anda. O que tem cor na tela é o
jogo.

O contexto de uso e as antirreferências estão em [PRODUCT.md](PRODUCT.md). O código é a
fonte da verdade: a cor, o material e a marca moram em `src/matrix.rs`, e a conta de cada
material em `src/matrix_luz.hlsl`. Os outros temas partem das constantes de `src/glass.rs`
(grafite e brasa); o Matrix veste as mesmas constantes em `QuadList::push`, então uma tela
escrita com `glass::` já sai certa em todos.

## Cor

| Papel | Em `glass.rs` | No Matrix |
|---|---|---|
| Foco e ação principal | `BRASA` | `LUZ` #2CF085 |
| Letra por cima da luz | `TINTA` | `TINTA` #01140A |
| Aberto ou ligado, sem o foco | `MORNO` | `MORNO` #0C3522 |
| Fundo | `INK` | `PRETO` #030605 |
| Fio e brilho | | `MENTA` #B5FFD5 |

- Um destaque só. Não há cor por categoria.
- Verde de pronto, amarelo e vermelho são estado, e o de pronto é mais quente que a luz.
- As cores do Discord, do WhatsApp e das lojas são delas e ficam no que é delas.
- Uma cor que não pode ser traduzida (a marca, a intro) é desenhada em `cores_exatas`.

## A célula

O quadradinho da marca é a única forma decorativa, e sempre quer dizer alguma coisa: o fio
debaixo da aba escolhida, a ponta da chapa em foco, a beira da arte que some no preto, a tela
que abre. Nunca vira padrão atrás de texto.

## Foco

O foco muda o preenchimento inteiro e inverte a letra; por isso se lê do sofá sem depender do
matiz. Use `glass::lens(..., calor)` para a chapa e `glass::letra(fria, calor)` para o que vai
por cima. O halo por baixo é posto pelo próprio `push`. Sobre a arte de um jogo, a moldura faz
o papel da chapa.

## Letra

Títulos em Chakra Petch (OFL), só nos cinco tamanhos de `layout::TITULOS`. O resto em
"Tungsten Sans" (nome interno), derivada da Barlow (OFL), embutida no executável. Frase
normal, sem sobretítulo em caixa alta. Nada abaixo de 20 px em 1080p.

O atlas tem 4096 de largura e a altura que os tamanhos da tela pedirem (2048 a 16384).
Um caractere novo precisa entrar no conjunto de `src/text.rs`, senão não aparece.

## Som

`src/matrix_som.rs`: um timbre só, a célula que acende, na escala de ré. Andar é uma célula,
confirmar são duas subindo, voltar as duas descendo, abrir um jogo quatro.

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
