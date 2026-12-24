# Vitrine 1.6.0 — recuperação por controle

Quando o dashboard falha, a Vitrine tenta abrir novamente duas vezes e depois
oferece uma recuperação própria, navegável pelo controle e independente do DX12.
Uma UI travada também pode ser reiniciada sem encerrar o processo do jogo.

- Novo supervisor `vitrine_shell.exe`, agora usado pelos atalhos e App Paths.
- Configurações → Sistema → Abrir recuperação; Voltar preserva o painel saudável.
- Reinício normal, gráficos de compatibilidade DX12 WARP e diagnóstico local.
- Confirmação de encerramento e símbolos coloridos originais de Xbox/PlayStation.
- Layout de recuperação em resolução nativa, incluindo 4K; ícones da lista de
  Configurações ajustados para caber nas oito categorias.
- Vida útil do GameInput corrigida para reabrir leitores com segurança; eventos
  de navegação e confirmação preservam sua ordem quando chegam juntos.
- Instância única do supervisor por perfil, espera por eventos e registros limitados.
- Setup com o supervisor, recursos incorporados, atalho de recuperação e documentação.

O dashboard normal continua em Rust/DX12 com BC7 e DirectStorage. A recuperação
usa desenho Win32 independente para poder abrir quando o renderizador principal
falha. O modo de compatibilidade é temporário e destinado a diagnóstico.

Boot direto sem Explorer, reversão de atualização e reassociação automática do
jogo após um crash do dashboard continuam pendentes. Manter um jogo aberto não
equivale a Quick Resume. Detalhes: [RECUPERACAO.md](RECUPERACAO.md).

Validação: 207 testes Rust; falhas e reinícios em processos descartáveis; controle
e botões na UI; retorno/troca de jogo pelo caminho supervisionado; superfícies
4K/720p. Rolagem supervisionada de 5.000 jogos: 0,189–0,190 ms de trabalho por
quadro, P95 0,241–0,242 ms. Não é latência física de USB até o display.

**Correção em 1.7.0:** a execução citada acima usou 51 jogos instalados; a opção
`--games 5000` não substituía uma biblioteca real não vazia. Os tempos não validam
5.000 jogos. A bancada foi corrigida e passa a registrar a quantidade efetiva.
