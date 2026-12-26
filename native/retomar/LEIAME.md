# Quick resume (experimental)

Leva um jogo aberto inteiro para o SSD (a RAM e a memória da placa) e o traz de volta de onde parou.
O Matrix usa isto ao trocar de jogo: ver `src/retomar.rs` (as decisões) e `src/game_session.rs`.

## As duas peças

- **`matrix_retomar.dll`** (`src/peca`) mora dentro do jogo. Entra quando ele abre e só observa o que ele
  cria na placa. Na hora de guardar, para o jogo num ponto seguro e solta a memória da placa aos lotes.
- **`matrix_retomar_host.exe`** (`src/condutor`) roda de fora, uma vez por pedido: lê a memória do jogo,
  comprime (LZ4) e grava; na volta, faz o contrário. Se ele cair no meio, a peça solta o jogo ou, se já
  não dá, encerra o jogo: nunca fica um processo preso.

As duas conversam por uma página dividida (`src/ponte.rs`), que o Matrix também lê.

```
matrix_retomar_host entrar  <pid> <nasceu> <exe> <pasta do jogo> <matrix_retomar.dll>
matrix_retomar_host guardar <pid> <nasceu> <arquivo> [prova]
matrix_retomar_host voltar  <pid> <nasceu> <arquivo>
```

Sai com `OK jogo=… total=…` ou `ERRO motivo`; os códigos estão no `erro` de `src/condutor/main.rs`.

## O que ele não faz

- **Não sobrevive a desligar o PC.** O processo continua aberto, parado e quase sem RAM. Só o conteúdo
  está no disco; os objetos dele no Windows e no driver, não.
- Só entra em jogo de 64 bits, sem proteção contra trapaça e que não seja online, aberto pelo Matrix.
- No Matrix, só com placa NVIDIA. `MATRIX_RETOMAR_TESTE=1` libera as outras, para a prova.
- O Windows mantém a promessa de memória de cada guardado. O Matrix não guarda mais um quando sobram
  menos de 16 GB dela.
- Para começar, quer até 6 GB de RAM livre: a memória da placa passa por ela a caminho do disco.

## O que já deu errado, para não repetir

- **Nunca `D3DKMTWaitForIdle` com o jogo usando `SubmitPresentToHwQueue`**: trava. A parada é pelo contador
  da fila de hardware.
- **A lista de regiões envelhece.** O Windows e o driver apagam pedaços de memória por conta própria com o
  jogo parado. A guarda a lê de novo a cada lote, e a volta só escreve no que ainda existe.
- **"Está na placa" pode ser mentira.** Com a placa cheia, o Windows aceita o pedido e deixa parte na RAM.
  A cópia da RAM só é solta com folga na placa e com o Windows dizendo que o lote voltou inteiro.
- **Tarefa nova com o jogo parado** corrompia a memória dele: o carregador aloca antes de avisar as DLLs.
  Entre preparar e seguir, `LdrInitializeThunk` segura quem nasce.

## A prova

```
cargo build --release --lib --bins --examples --target-dir <saída>
powershell -File prova.ps1 -Saida <saída>/release -Pasta <pasta de trabalho> -Vezes 3 -Jogos 2 -Nascem
```

O joguinho (`examples/joguinho.rs`) desenha em DX12 na placa integrada e confere byte a byte a RAM e a
memória da placa depois de cada volta. `-Prova confere | falha-cedo | falha-tarde | cai-cedo | cai-tarde`
provoca as panes. `-Nvidia` usa a placa NVIDIA.
