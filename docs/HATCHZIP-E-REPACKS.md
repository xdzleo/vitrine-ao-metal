# Descompactar com HatchZip e instalar repacks

Até aqui a Vitrine baixava e parava: `.rar`, `.zip` e `.7z` terminavam em "abrir
a pasta", e um repack com `setup.exe` nem virava cartão na biblioteca. Agora o
caminho vai do download ao jogo pronto, pelo controle.

    download terminou
      ├─ .zip/.7z/.rar → HatchZip descompacta, cortando o arquivo
      ├─ instalador reconhecido → cartão "Instalar"
      │     └─ A → instala em silêncio, apagando cada .bin já lido
      │           └─ jogo na biblioteca, repack apagado
      └─ executável → cartão "Jogar"

## HatchZip (`src/hatch.rs`)

[HatchZip](https://github.com/xevrion/hatchzip) extrai de trás para a frente e
corta o arquivo a cada parte gravada: um `.rar` de 60 GB que vira 70 GB precisa
de ~70 GB livres, não de 130. Vai junto o binário oficial 0.1.8, sem modificação
(`vendor/hatchzip`), conferido por SHA-256 antes de cada uso e na hora de
empacotar. Roda sem janela, em prioridade abaixo do normal, e morre com a Vitrine.

| Situação | O que acontece |
|---|---|
| ZIP, 7z, RAR4, RAR5, volumes (`.part1.rar`, `.r00`, `.7z.001`) | Extrai cortando; o arquivo some no fim |
| RAR sólido | Não dá para cortar: extração comum, e o arquivo sai só depois do sucesso (o disco precisa de arquivo + jogo) |
| Sem espaço (saída 3) | Nada é tocado; a linha mostra o motivo e **A** tenta de novo |
| Danificado ou com senha | Nada é removido; a linha mostra o motivo |
| Vitrine fechada no meio | O diário (`*.hatchzip`) fica; a próxima abertura retoma |

O progresso vem do próprio disco: quanto do arquivo já foi consumido.

## Instalar repacks (`src/instalador.rs`)

A receita vem do fork [Hydra-xbox-steam](https://github.com/xdzleo/Hydra-xbox-steam)
(`src/main/services/installer`), onde foi verificada num repack FitGirl de verdade
e no instalador offline do GOG:

- a família vem do binário, não do nome; `unins*` e afins nunca rodam sozinhos;
- Inno: `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /LOG= /DIR=`; NSIS: `/S /D=`;
  MSI: `msiexec /i /qn /norestart`; família desconhecida abre normal, e nada é apagado;
- sucesso é o código 0/3010/1641 **ou** o log dizendo
  `Installation process succeeded` (o setup do GOG instala e morre depois);
- a pasta do jogo é `Directory for uninstall files:` no log.

O jogo vai para a pasta de downloads, ao lado do repack: mesmo disco, então cada
parte apagada vira espaço para o que está saindo. A instalação é silenciosa, então
componentes opcionais (idiomas, extras) ficam no padrão do repack.

### Apagar cada `.bin` durante a instalação

Escolha consciente, no espírito do HatchZip. A cada segundo, o Gerenciador de
Reinicialização do Windows diz quem está com cada parte aberta, sem abrir o
arquivo. A parte `N` só sai quando:

- ela foi vista em uso nesta instalação;
- uma parte **posterior** está aberta há pelo menos 8 s seguidos, então uma olhada
  rápida em todas (verificação) não conta;
- ela está fechada há pelo menos 10 s;
- a consulta respondeu: "não sei" nunca vira "pode apagar".

Partes `optional` e `selective` só saem no fim, com o resto do repack.

**O risco:** se o instalador falhar depois que partes saíram, o repack precisa ser
baixado de novo. A linha diz isso, e o cartão volta a "Baixar" na próxima abertura.

### Apagar o repack no fim

Só se o jogo foi achado, e com as travas de `recusa_apagar`: nunca se o destino for
desconhecido, se o jogo estiver dentro da pasta baixada, se a pasta contiver a raiz
de downloads ou estiver fora dela.

### A Vitrine fechou durante a instalação

O instalador não depende dela e continua. O bilhete `vitrine.instalando` na pasta do
repack deixa a próxima abertura conferir o log e fechar o ciclo. Enquanto a Vitrine
está fechada, nenhuma parte é apagada.

## Como testar

```
python scripts/repack-smoke.py --iscc CAMINHO\ISCC.exe
```

Compila `scripts/repack-fixture.iss`, um Inno Setup real que dá uma olhada rápida em
cada `.bin` e depois lê um por vez, e leva pela fila inteira, sem rede externa e sem
jogo nenhum. Se uma parte necessária sumir, a instalação falha.

Conferido em 31/10/2026:

| Teste | Resultado |
|---|---|
| Fila → HatchZip → "Instalar" → silencioso → jogo na biblioteca | Partes apagadas aos 24, 35 e 47 s; instalado aos 50 s; repack apagado |
| Instalador que falha na 3ª parte | Linha "FALHOU · baixe de novo"; `fg-03` e `fg-04` continuam; cartão volta a "Baixar" |
| Instalação que terminou com a Vitrine fechada | A abertura seguinte registra o jogo e apaga o repack |
| Arquivos de teste do HatchZip | RAR4 e RAR5 em volumes, 7z e RAR sólido ok; senha responde sem travar e não toca no arquivo; danificado não remove nada |

## O que não foi conferido

- **Nenhum repack real de FitGirl ou DODI passou por este código.** Os argumentos
  silenciosos foram verificados no fork do Hydra; a regra de apagar `.bin` só rodou
  contra o instalador de teste. Um repack que volte a uma parte já largada falharia.
  Vale começar por um jogo pequeno.
- **Aviso do UAC:** o instalador de teste não pede administrador. Um repack que peça
  mostra a janela do Windows, que não responde ao controle.
- O HatchZip é um projeto novo (primeira versão em outubro de 2026) e sem assinatura
  digital; alguns antivírus podem reclamar.
