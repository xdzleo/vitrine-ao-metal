# Matrix 3.2.0 — torrent mais rápido, vários jogos baixando juntos, o PC pelo celular e o quick resume (experimental)

> **Desta vez, instale pelo Setup, por cima da versão que você tem.** O repositório mudou de nome, e as versões
> até a 3.1 não encontram a atualização pelo menu. A partir da 3.2, o menu volta a funcionar. Contas, jogos, capas
> e ajustes continuam onde estavam.

**Os destaques**

- **Torrent de 1,8 a 3,3 vezes mais rápido** nos quatro arquivos que medimos, com um motor novo.
- **Até 5 jogos baixando ao mesmo tempo**, e o Y põe um deles na frente.
- **O PC inteiro pelo celular**, até com o Matrix fechado.
- **Quick resume, ainda experimental:** troque de jogo e volte de onde parou.

---

## Downloads

- **Motor novo:** o torrent agora baixa pelo rqbit. Se ele passar 60 segundos sem receber nada, o motor antigo
  (libtorrent), também ajustado, continua do mesmo ponto.

| MB nos primeiros 25 segundos | Matrix 3.1 | Matrix 3.2 |
|---|---|---|
| Ubuntu 26.04 | 1209 | **2388** |
| Debian 13.8 DVD | 478 | **959** |
| Ubuntu Server 26.04 | 351 | **1148** |
| Ubuntu 25.10 | 328 | **597** |

  Média de duas rodadas numa internet de 1 Gbps. A velocidade depende de quem está enviando o arquivo.
- **Vários de uma vez:** 3 de fábrica, de 1 a 5 em Configurações > Downloads. O espaço que os outros ainda vão
  usar já é descontado do disco.
- **Prioridade:** em Downloads, Y põe o jogo na frente. Os outros só ficam mais lentos se isso ajudar o
  escolhido. Não vale para o que a Steam ou a loja Xbox baixam.
- **Pausar e retomar** continua de onde parou, sem conferir o disco de novo.
- **Pasta nova:** os jogos novos vão para `MatrixGames` em vez de `VitrineGames`. Os que você já tem ficam onde
  estão.

## Quick resume (experimental)

- Ao abrir outro jogo, o anterior vai para o SSD (a RAM e a memória da placa) e depois volta de onde parou. A
  lista dos guardados fica no menu rápido.
- **Vem ligado.** Para desligar: Configurações > Aplicativos > Quick resume.
- Só em placa NVIDIA, jogo de 64 bits, sem proteção contra trapaça, que não seja online e aberto pelo Matrix.

## No celular

- **Página refeita:** ligar o Matrix, abrir jogos, usar o celular como controle, trocar de tela e de resolução,
  mexer no som e na música, ver capturas, baixar, e desligar o PC.
- **Funciona com o Matrix fechado:** um programa pequeno abre com o Windows, sem administrador, e atende só a
  rede de casa. Para não ter nada disso, desligue o celular nas Configurações.

## Correções

- **Barra de tarefas do Windows:** a peça do Matrix que a esconde agora sai da memória quando termina. Antes as
  cópias se acumulavam no Explorer, e a barra podia continuar escondida.
- **Aviso do Firewall:** o cartão "permitir ou bloquear" não aparece mais. Com o Matrix aberto, um programa
  novo que pede para receber conexões fica bloqueado, sem nada na tela.

## O que saber

- **O quick resume pode falhar.** Ele foi testado com um programa de prova em vídeo integrado, ainda não com
  jogos de verdade numa placa NVIDIA. Salve antes de trocar de jogo. Se um jogo não abrir ou fechar sozinho,
  desligue o quick resume e abra uma issue.
- **Desligar o PC fecha os jogos guardados.** Pelo Matrix, você é avisado antes.
- **As telas novas, a página do celular com o Matrix aberto e a correção da barra** passaram nos testes
  automáticos, mas ainda não foram usadas no dia a dia.
- **Se não der para criar sala ou receber amigos num jogo novo**, libere-o no Firewall do Windows. Para o Matrix
  voltar a perguntar, ponha `avisos_firewall=1` em `%LOCALAPPDATA%\Vitrine\preferencias.txt`.

## Créditos

- Torrent: [rqbit](https://github.com/ikatson/rqbit) (Apache-2.0) e, de reserva,
  [libtorrent](https://libtorrent.org) com a ponte do [Hydra](https://github.com/hydralauncher/hydra) (MIT),
  modificada aqui.

O Matrix não é afiliado à NVIDIA, à Microsoft, à Sony, à Valve, à Ubisoft nem às outras marcas citadas, nem ao
filme de mesmo nome. As marcas são dos seus donos.
