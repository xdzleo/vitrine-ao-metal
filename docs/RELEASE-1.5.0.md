# Vitrine 1.5.0 — aplicativos pelo controle

- Assistente em Configurações → Aplicativos, com ações reais via UI Automation.
- Leitura de acessibilidade isolada em `ui_bridge.exe`, com limite de tempo.
- Teclado na tela para campos, senhas mascaradas e página de símbolos.
- Alternativas de Tab/Enter/Esc e mouse virtual, restritas à janela selecionada.
- Observação de launchers conhecidos e saída do assistente quando o jogo aparece.
- A sessão passa a distinguir launchers conhecidos de processos de jogo e aceita
  comandos enquanto espera o launcher, inclusive durante um login demorado.
- GameInput 3 por callbacks e histórico de leituras, com alternativas HID/XInput.
- Setup com o auxiliar, documentos e redistribuível oficial do GameInput.
- Roteiro HYPER CONSOLE registrado. Boot dedicado, Recovery, overlay geral e
  suspensão de jogos continuam pendentes; esta versão não substitui o shell do Windows.

O renderer permanece Rust/DirectX 12 e utiliza os recursos BC7/DirectStorage
existentes. As chamadas a providers UIA executam em um auxiliar separado do renderer.
Os números e a cobertura dos testes estão em `docs/ASSISTENTE.md`.
