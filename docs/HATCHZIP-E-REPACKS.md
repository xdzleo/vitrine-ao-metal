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

- a família vem do binário, não do nome; `unins*` e afins nunca rodam sozinhos. Quem
  manda é a casca de fora: um setup dentro de um 7-Zip ou de um IExpress aparece cru no
  meio da carga, então as marcas valem no próprio executável e no começo da cauda;
- tudo roda numa área de trabalho invisível (`src/piloto.rs`), nunca na tela;
- Inno: `/SP- /SILENT /SUPPRESSMSGBOXES /NORESTART /NOCANCEL /LOG= /DIR=` (o `/SILENT`
  mostra a barra, e a barra dá a porcentagem); NSIS: `/S /D=`; MSI: `msiexec /i /passive
  /norestart` com `INSTALLDIR`, `INSTALLFOLDER` e `APPLICATIONFOLDER`; InstallShield,
  Advanced Installer, WiX Burn, Wise, Setup Factory, InstallAware, InstallBuilder,
  install4j, Clickteam, Squirrel (`--silent`; vai sempre para a pasta do usuário) e
  Velopack (`--silent --installto`) com o modo silencioso de cada um;
- autoextraível (7-Zip, WinRAR, IExpress): extrai ao lado do destino e instala o que vier
  dentro. O que roda um programa no fim (o `RunProgram` do 7-Zip, o `Setup=` do roteiro do
  WinRAR, que mora no comentário cru no começo do RAR5) é embrulho de instalador: roda
  inteiro, e o piloto responde o setup de dentro; `.iso`: montada, instalada de dentro (ou
  copiada, com o jogo pronto) e desmontada;
- sem modo silencioso, ou quando ele falha: o piloto responde o assistente (licença,
  pasta, "abrir o jogo" desmarcado, ofertas recusadas; nunca Cancelar, Voltar nem
  Reiniciar). A página que só mostra a pasta (InstallShield) ganha um "Procurar", uma vez
  por instalação, e a pasta vai no campo da janela de escolher. Número de série, senha ou
  tela que ele não entende: desiste, e o A abre o instalador na tela;
- a porcentagem: a barra do instalador, lida da janela escondida; sem barra, quanto ele já
  leu do pacote (no MSI, somado ao que o serviço do Windows Installer leu), numa régua por
  família medida em instaladores de verdade (`leituras_do_pacote`; o diário anota quanto
  cada rodada leu e gravou). Depois que o instalador pergunta alguma coisa, a estimativa
  para e só a barra dele vale;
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

### Depois de instalar: extras do script

Depois de "Installation process succeeded", o script da FitGirl roda extras com tela e
espera cada um: o QuickSFV conferindo os arquivos (não fecha sozinho) e o
`dxwebsetup.exe` parado no contrato. A Vitrine lê no log do Inno qual passo está
rodando ("-- Run entry --") e fecha o QuickSFV, o DirectX e o Visual C++. Medido no
Hollow Knight da FitGirl, onde o setup ficaria parado para sempre.

No lugar dos redistribuíveis do script (desde a 1.19.17, escolha do dono): com o jogo
no disco, `runtimes.rs` lê o que os executáveis dele importam e instala, calado, **só
o runtime que falta** — primeiro o instalador que veio no repack (a `_Redist` da
FitGirl), senão o oficial, sempre com a assinatura digital conferida. Ver
`docs/RELEASE-1.19.17.md`.

Instalar o mesmo título de dois repacks não junta as pastas: o segundo vai para
"Jogo (2)".

### DODI: sem o setup dela

O `Setup.exe` da DODI é Inno por fora, mas abre uma tela própria que ignora o modo
silencioso e espera para sempre (medido no Hollow Knight da DODI: 12 minutos parado,
sem reagir a clique nem tecla). A receita vem do fork do Hydra (`installer/dodi.ts`,
`native/hydra-unarc`): os `data*.doi` são arquivos FreeArc comuns, e o `unarc.dll`
os desempacota direto.

1. O innoextract tira do próprio `Setup.exe` o `unarc.dll`, o `arc.ini` e os
   descompactadores externos (srep, lolz, xtool). O `unarc.dll` é GPL e não vem com a
   Vitrine: vem do repack baixado.
2. O `unarc_host.exe` (32 bits, porque o `unarc.dll` é) desempacota os `data*.doi`
   em ordem no destino. Os outros `.doi`, como a trilha sonora, são opcionais e
   ficam de fora.
3. **Igual ao HatchZip, que não lê FreeArc: o disco nunca precisa de mais que o
   espaço do jogo.** O `.doi` que não vai ser instalado sai na primeira parte
   liberada, quando o desempacotador já mostrou que abre o repack (antes disso, se ele
   não abrir, quem tenta é o setup do próprio repack, que precisa de tudo inteiro). O que
   está sendo lido devolve ao disco o trecho que já ficou para trás: o arquivo vira
   esparso (NTFS) e `FSCTL_SET_ZERO_DATA` desaloca o começo, a cada 16 MB, mantendo
   32 MB atrás da posição de leitura. Cada `.doi` sai inteiro quando termina. Só
   libera se o total que o FreeArc informa é o tamanho do arquivo no disco (aí o
   "lido" é posição no arquivo e o que ficou para trás não volta a ser lido).

**Pede administrador**, como o próprio setup da DODI: o `cls-lolz` cria memória
compartilhada em `Global\`, e sem elevação para numa caixa "Can't create read
mapping!". Onde o Windows mostra o aviso do UAC, ele aparece uma vez por instalação.

Fechar a Vitrine no meio não perde nada: os `.doi` que já saíram estão inteiros no
destino, e a próxima abertura desempacota os que restam, na mesma pasta.

**Quando o caminho direto não abre o repack** (um setup de Inno novo demais para o
innoextract, um método de compressão que o unarc não tem) e nenhuma parte foi gasta, o
que ele escreveu no destino sai e quem tenta é o setup do próprio repack, pelo piloto.
Na DODI, cuja tela própria o piloto não lê, isso termina no A, que abre o setup na
tela.

Conferido em 01/11/2026 com Hollow Knight da DODI (repack 1,14 GB → jogo 7,6 GB):

| Teste | Resultado |
|---|---|
| Vitrine aberta com o repack baixado | Instalou sozinho em 19 s; `.doi` e repack apagados; jogo na biblioteca |
| Disco virtual com o repack e só 100 MB além do jogo final | Instalou; menor espaço livre 14 MB; 1.085 MB devolvidos durante |
| Arquivos instalados contra uma extração sem liberar nada | 1.746 de 1.746 idênticos (SHA-256) |

Do jeito antigo (repack inteiro até o fim) o mesmo disco precisaria de ~1,1 GB a mais.

O que fica fora da conta: o `srep` de alguns repacks grava temporários na pasta da
Vitrine em `%TEMP%`. No Hollow Knight não apareceu; num jogo grande, pode.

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

- **Nenhum repack real da FitGirl passou por este código.** Os argumentos silenciosos
  foram verificados no fork do Hydra; a regra de apagar `.bin` só rodou contra o
  instalador de teste. Um repack que volte a uma parte já largada falharia. Da DODI,
  só o Hollow Knight. Vale começar por um jogo pequeno.
- **Aviso do UAC:** o instalador de teste não pede administrador. Um repack que peça
  mostra a janela do Windows, que não responde ao controle.
- O HatchZip é um projeto novo (primeira versão em outubro de 2026) e sem assinatura
  digital; alguns antivírus podem reclamar.
