# Testes sem interromper a área de trabalho

O padrão desta bancada é executar oculto. Não abrir jogos/launchers de teste,
roubar foco nem capturar o controle físico do usuário durante trabalho automático.

- `cargo test --all-targets -j 1`: lógica, persistência e protocolo.
- `cargo build --release --bins -j 1`: compilação com menor pico de memória.
- `python scripts/background-smoke.py`: Home, biblioteca, ajustes e 5.000 entradas,
  em 3840×2160. Confere que nenhuma janela ficou visível ou tomou o foco.
- `python scripts/idle-smoke.py`: repouso e pulsos do renderer para o supervisor,
  com perfis isolados e sem janela visível.
- `python scripts/game-background-smoke.py --target-dir C:/Users/admin/.vt2`:
  DLL e auxiliar reais de 32 e 64 bits em executáveis Win32 sintéticos ocultos.
  Confere identidade, recusa de anti-cheat e de executável sem perfil, ativação,
  mensagens de foco, XInput carregado depois, desativação, lease e saída do dono.
  Precisa de duas telas; `--simulate-second-monitor` permite substituir apenas a
  consulta de monitor dentro do executável de teste quando só há uma. O relatório
  distingue `physical` de `simulated`. Não instala monitor virtual nem toca em jogos.
- `native/retomar/prova.ps1`: guarda e traz de volta jogos de mentira na placa integrada, conferindo a
  RAM e a memória da placa a cada volta. Como rodar: `native/retomar/LEIAME.md`.
- O celular: `matrix_celular.exe --porta 18370 --ensaio` atende só dentro do PC e responde tudo sem
  mudar telas, som, música, energia nem programas. A chave de entrar é a de
  `%LOCALAPPDATA%\Vitrine\celular.txt`, no cookie `t`.
- O teste do instalador usa identidade separada, instalação silenciosa e render
  oculto do aplicativo instalado. Não inicia a interface Recovery na área de trabalho.

O parâmetro `--background-test --console-test-dir DIRETORIO` cria um perfil próprio,
usa a mesma renderização DX12 e aguarda a conclusão da GPU, mas não apresenta os
quadros no monitor. Desativa entrada física e abertura de processos externos de
bancada. Imagens são lidas diretamente do alvo gráfico após a fence.

Esses intervalos **não são FPS do monitor nem latência física**. Uma comparação
com apresentação/VSync exige outra bancada, explicitamente interativa. Scripts de
launcher, UIA e comparação de apresentação exigem `VITRINE_FOREGROUND_TESTS=1`;
o agente não deve ativar essa opção sem o usuário solicitar testes na tela.

Ações injetadas no consumidor do controle não certificam polling USB/Bluetooth,
Guide físico nem todos os drivers. Testes de mouse nativo exigem uma janela
interativa real e não devem ser reportados como executados enquanto minimizados.
