# Tungsten 1.19.16 — o tema Xbox, a intro e o Firewall pelo controle

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**Tema Xbox**

- **Configurações > Temas**: o novo tema **Xbox**, no layout do Xbox Series atual (a fileira de
  jogos, os cartões largos, o guia do botão Xbox), com a letra, os cantos e o foco do console
  também nas Configurações, nos Downloads, nas conversas e no perfil.
- **Intro e sons de um pacote**: em Configurações > Temas, baixar do link copiado ou escolher do PC
  um vídeo, sons soltos, um `.zip` ou um pacote do Playnite (`.pext` e `.pthm`). Nada vem embutido.

**Firewall pelo controle**

- **O aviso do Windows não aparece mais** enquanto o Tungsten está aberto. Quando um programa novo
  quer receber conexões da rede, um cartão ao lado pergunta: **A permite, B recusa**, e a regra
  fica criada. Os botões só valem um segundo depois de o cartão aparecer, para um A do jogo não
  responder sem querer. Ao fechar o Tungsten, o aviso do Windows volta como estava.

**Correções**

- Capas que faltavam em jogos baixados pelo app.
- As capas quadradas do tema voltam em toda abertura.
- Várias telas com "Jogo da TV sem foco": a barra e a memória das janelas funcionam.
- Os vídeos do PS5ish cobrem a tela inteira, sem o fio preto na borda.

## Validação

- 779 testes automáticos, nenhuma falha.
- Firewall: no app de verdade (permitir, recusar, botão cedo, dois avisos em fila) e o caminho sem
  o aviso do Windows num teste real como administrador.
- Ainda não validado nesta versão: o teste das duas telas com a TV ligada.
