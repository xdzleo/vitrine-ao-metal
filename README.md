# Vitrine

Uma biblioteca de jogos para Windows que desenha direto na placa de vídeo.

A aparência é a do [Omakade](https://github.com/btsouth/omakade) — grade de
capas, cabeçalho com abas e busca, cartão com pílula de estado e barra de
progresso. A conta e as conquistas vêm do Xbox. Entre o estado e o pixel não há
navegador, motor de jogo nem camada de interface de propósito geral: Win32 e
DirectX 12, uma chamada de desenho por quadro.

## Números

Medidos, não estimados — RTX 5090, 2560x1440, 547 títulos, 359 Hz:

    CPU por quadro              mediana 0.154 ms | p95 0.203 ms | pior 0.727 ms
    intervalo entre quadros     mediana 2.772 ms
    chamadas de desenho/quadro  1
    retangulos por quadro       1622
    memoria do quadro           1.3 MB de 8 MB, zero alocacao no laco

O custo por quadro depende do tamanho da janela, não do tamanho da biblioteca.

## Compilar e rodar

```
cargo build --release
target\release\vitrine.exe
```

Atalhos: setas navegam, Enter marca favorito, F2 abre a busca, F5 entra na
conta do Xbox, Esc sai.

Para conferir sem tomar a tela:

```
target\release\vitrine.exe --frames 400 --shot tela.bmp
```

## Xbox

`F5` procura o token de sessão na memória do aplicativo Xbox aberto, valida
contra o serviço, e então lê o perfil, a lista de títulos, o tempo jogado e a
contagem de conquistas de cada um. O aplicativo oficial precisa estar aberto e
com a conta ativa.

A lógica Xbox inteira vem do `xau-core`, embarcado em `vendor/xau-rs`.

## Estrutura

    src/main.rs      janela, DirectX 12, laco de quadro
    src/layout.rs    onde cada coisa fica na tela
    src/theme.rs     paleta e medidas
    src/library.rs   a biblioteca em arrays paralelos
    src/text.rs      atlas de glifos
    src/arena.rs     memoria do quadro
    src/input.rs     thread de entrada e fila sem travas
    src/xbox.rs      ponte com a conta do Xbox

O plano de execução e as decisões de arquitetura estão em
[docs/PLANO.md](docs/PLANO.md).
