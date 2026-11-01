# Vitrine 1.9.4 — Install do site, HatchZip e repacks

O botão Install da biblioteca do Hydra agora funciona na Vitrine. E o download vai
até o jogo pronto: descompacta sozinho e instala repacks pelo controle.

**Botão Install**

- Clicar em Install em `library.hydra.wiki` cadastra a fonte de uma vez e leva a
  Ajustes → Fontes, abrindo a Vitrine se ela estiver fechada. Sem confirmação na
  Vitrine, por escolha. O custo: qualquer página pode cadastrar uma fonte. Ela
  aparece em Fontes, sai com dois X e só entra se for uma fonte válida.
- No Firefox, a primeira vez pergunta: marque "sempre permitir" e os cliques
  seguintes vão direto. Quem pede é o navegador.
- Um Hydra instalado continua dono do botão: a Vitrine não toma o lugar dele.

**Fontes**

- Fontes de `hydralinks.cloud` bloqueadas pelo Cloudflare usam a cópia de mesmo
  nome em `ArnamentGames/HydraLinks`, quando existe. A linha da fonte avisa: essa
  cópia está parada desde fevereiro de 2025.
- As capas não seguram mais a fila de fontes: um comando novo interrompe o download
  delas, que retoma depois.

**Descompactar com HatchZip**

- `.zip`, `.7z` e `.rar`, inclusive em volumes, são extraídos cortando o arquivo a
  cada parte gravada: um `.rar` de 60 GB que vira 70 GB precisa de ~70 GB livres,
  não de 130. Fechou a Vitrine no meio? A próxima abertura retoma.
- RAR sólido não dá para cortar: extração comum, e o disco precisa de arquivo + jogo.

**Instalar repacks**

- Repack com instalador vira cartão "Instalar". Com **A**, ele instala em silêncio,
  coloca o jogo na biblioteca e apaga o repack.
- Cada `.bin` é apagado durante a instalação, depois que o instalador passa para a
  parte seguinte. **O risco:** se o instalador falhar depois disso, o repack precisa
  ser baixado de novo. A linha avisa.

**O que não foi conferido**

- **Nenhum repack real de FitGirl ou DODI passou por este código**, só um instalador
  Inno Setup de teste. Comece por um jogo pequeno.
- Um repack que peça administrador mostra a janela do Windows, que não responde ao
  controle.
- O botão Install foi testado no Firefox. Chrome e Edge não foram testados.

Instale **Vitrine-1.9.4-Setup.exe**. O pacote Dashboard serve ao atualizador
integrado, com supervisor 1.8.0 ou posterior, **mas o botão Install depende do
supervisor novo e só funciona depois de instalar pelo Setup**. Releases anteriores
preservadas.

[HatchZip e repacks](HATCHZIP-E-REPACKS.md) · [Fontes do Hydra](FONTES-HYDRA.md)
