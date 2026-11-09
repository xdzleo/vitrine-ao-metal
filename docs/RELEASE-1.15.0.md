# Tungsten 1.15.0 — Ajustes do jogo com RenoDX, saves de repack e correções no Discord e nos emuladores

A ficha do jogo ganha um botão **Ajustes**: o save do jogo (inclusive de repack), a troca com o
save do Xbox e o RenoDX (HDR) instalado com um botão. O login do Discord não trava mais, e os jogos
de emulador deixam de aparecer repetidos ou no emulador errado.

> A atualização pelo menu funciona a partir da 1.10.0 (o supervisor não mudou). De uma 1.9.x,
> instale pelo Setup.

**Ajustes do jogo (ficha de jogo instalado)**

- O botão **Ajustes** junta o que antes eram "Sincronizar Xbox" e "Save": as pastas de save do
  jogo, a troca com a nuvem do Xbox e o RenoDX.
- **RenoDX:** a Tungsten acha o mod do jogo no catálogo do RenoDX (pelo appid da Steam ou pelo
  nome exato), baixa o ReShade com suporte a addon do site oficial, confere a assinatura antes de
  usar, escolhe o executável certo do jogo e instala o ReShade e o addon na pasta dele. Remover
  devolve a pasta como estava (um ReShade que já existia é guardado e volta).
- **Saves de repack:** o save de jogo de repack é achado pela pasta do jogo e pelo appid que o
  crack informa (Goldberg, OnlineFix e outros).
- **Steam e Xbox:** o save do jogo da Steam casa com o do Xbox pelo nome dos arquivos (Cyberpunk,
  Baldur's Gate 3), e saves que só existem no Xbox podem vir para o PC. Quando o Xbox fica de
  fora, a linha diz por quê.

**Discord: login e conexão**

- Quem já está logado não vê mais a tela de entrar pelo QR ao abrir a aba (a Tungsten esperava a
  página do Discord, às vezes por segundos, antes de mostrar "Conectando").
- Apertar A mais de uma vez no login não recomeça mais o QR code.
- Reconectando, a aba continua funcionando com as conversas guardadas, inclusive para sair da
  conta. Antes ela travava, e sem conexão não havia como sair.
- A reconexão de rotina que o Discord pede de tempos em tempos acontece sem aviso e sem tirar a
  lista da tela (antes: pelo menos 4 s fora e "Reconectando ao Discord...").

**Emuladores e repacks de console**

- ISO de PS1 vai para o DuckStation (antes ia para o PCSX2 e não abria): o disco diz se é PS1 ou
  PS2.
- Repack de Switch com update e DLC mostra só o jogo (antes, cada `.nsp` virava um cartão que não
  abria). Vale para o Switch 2.
- O update de um jogo de PS3 em `dev_hdd0/game` não aparece mais como um segundo jogo.
- ROMs de cartucho em `.zip` (o formato mais comum) aparecem nos Clássicos e abrem no RetroArch.
- Jogo de vários discos com `.m3u` aparece uma vez só, e não um cartão por disco.

**Limites conhecidos**

- RenoDX: instalado e removido numa cópia de um executável de jogo; jogar com o HDR ligado num
  jogo real não foi testado.
- Saves de repack: conferido com pastas montadas como as dos repacks; nenhum repack real estava
  instalado para conferir.
- Troca de save Steam ↔ Xbox: conferido pelo plano (o que seria copiado), sem aplicar num jogo.
- Discord: as correções de login e reconexão não foram testadas com uma conta real.
- Emuladores: conferido com arquivos de teste (ISO, PARAM.SFO, `.zip`, `.m3u`); os jogos não
  foram abertos nos emuladores.
