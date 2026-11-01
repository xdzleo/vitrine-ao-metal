# Vitrine 1.9.5 — Repacks instalam sozinhos, DODI incluída

Baixou, instalou: repack de FitGirl e da DODI vira jogo na biblioteca sem apertar
nada e sem janela de instalador na frente. E o disco nunca precisa de mais que o
espaço do jogo.

**Instala sozinho**

- Download que termina com instalador reconhecido instala na hora, sem o **A**. Repack
  que já estava esperando no cartão "Instalar" instala ao abrir a Vitrine.
- Uma tentativa por repack: se falhar com as partes inteiras, fica o cartão e o **A**
  tenta de novo.

**DODI**

- O instalador da DODI abre uma tela própria que ignora o modo silencioso e fica
  parada para sempre (foi o que aconteceu na 1.9.4). Agora a Vitrine não usa o
  instalador: desempacota os `data*.doi` direto, com o `unarc.dll` que vem dentro do
  próprio repack. Receita do fork [Hydra-xbox-steam](https://github.com/xdzleo/Hydra-xbox-steam).
- Pede administrador, como o próprio instalador da DODI pediria. Onde o Windows mostra
  o aviso do UAC, ele aparece uma vez por instalação.

**Igual ao HatchZip: nunca mais que o espaço do jogo**

- O `.doi` que não vai ser instalado (a trilha sonora) sai antes de começar. O que está
  sendo lido devolve ao disco o trecho que já foi lido, e cada `.doi` sai inteiro ao
  terminar.
- Medido: num disco com o repack e só 100 MB além do jogo final, o Hollow Knight da
  DODI instalou, com os 1.746 arquivos idênticos a uma instalação normal. Antes
  faltaria ~1,1 GB.
- O risco é o mesmo das partes `.bin`: se a instalação falhar no meio, o repack precisa
  ser baixado de novo.

**FitGirl**

- Depois de instalar, o script da FitGirl abria o QuickSFV (conferência de arquivos) e
  o instalador do DirectX, e esperava cada um ser fechado na mão. Agora a Vitrine
  fecha o QuickSFV, o DirectX e o Visual C++ do script, e nada roda no lugar: o jogo
  já está no disco.
- O mesmo jogo vindo de dois repacks não instala mais um por cima do outro: o segundo
  vai para "Jogo (2)".

**O que não foi conferido**

- Só o Hollow Knight passou pelo caminho inteiro, da DODI e da FitGirl. Jogos grandes
  ainda não. Alguns repacks grandes da DODI usam o `srep`, que pode gravar temporários
  em `%TEMP%`, fora da conta de espaço.
- Repack da FitGirl com Visual C++ no script ainda não passou por aqui.

Instale **Vitrine-1.9.5-Setup.exe**. O pacote Dashboard serve ao atualizador
integrado, com supervisor 1.8.0 ou posterior; o botão Install do site (1.9.4) depende
do supervisor novo e só funciona depois de instalar pelo Setup. Releases anteriores
preservadas.

[HatchZip e repacks](HATCHZIP-E-REPACKS.md)
