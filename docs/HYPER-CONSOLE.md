# HYPER CONSOLE

Direção do produto definida em 8 de setembro de 2026. A Vitrine é a implementação
atual do painel nativo; Windows NT, WDDM e os drivers continuam sendo a plataforma.
Esta arquitetura descreve também trabalho futuro: não é uma lista de funções entregues.

```text
HYPER SHELL (Rust, DirectX 12)
  ├── Home / biblioteca / catálogo / configurações
  ├── Entrada: GameInput + compatibilidade HID/XInput
  ├── Sessão de jogo e conquistas
  ├── Assistente de aplicativos
  │     ├── observador WinEvent
  │     ├── processo MTA de UI Automation, descartável
  │     └── teclado/mouse virtual com janela verificada
  └── Recursos gráficos: cache BC7 / DirectStorage / fallback
                ↓
  Win32 · DirectX 12 · WDDM · áudio · rede · armazenamento
                ↓
             Windows NT
```

## Critérios de arquitetura

- O controle é a interface principal, inclusive nos formulários e na recuperação.
- Rede, downloads e UI Automation não executam no caminho de renderização.
- A cena utiliza o renderer DX12 e os atlas existentes; o assistente não introduz navegador.
- O painel parado não precisa desenhar continuamente. A entrada desperta o consumidor.
- Perfis de launcher descrevem identificação e seleção inicial. Nunca autorizam um clique automático.
- Dono de sessão é um processo verificado por handle e tempo de criação, não apenas um PID.
- Medir processamento, descoberta UIA, entrada→present, I/O e abertura separadamente.
  Não confundir tempo de CPU com atraso físico do controle ou scanout do monitor.
- APIs modernas são escolhas verificáveis, não prova de superioridade sobre consoles comerciais.

## Entregas e próximos marcos

| Marco | Situação |
|---|---|
| Biblioteca de instalações, catálogo, downloads, execução e retorno | Existem; validações por subsistema continuam necessárias |
| Assistente UIA, teclado e mouse virtual | Painel nativo de launcher e prazo de 15 s na 1.8.1; cobertura depende do aplicativo |
| GameInput 3, HID/XInput de compatibilidade | Implementação 1.5.0; taxas físicas dependem do dispositivo |
| Boot direto → Home, sem Explorer visível | Política CustomShell por conta implementada em desenvolvimento; login real ainda não validado |
| Home com jogo atual e acesso aos conteúdos | Implementação 1.7.0; histórico persistente e reidentificação de sessão implementados após 1.7.0 |
| Menu PS/Xbox: retomar, Home, áudio, fechar jogo e energia | Implementação 1.7.0; captura, gravação com áudio e CPU/RAM implementados após 1.7.0 |
| Configurações nativas de áudio/energia | Volume/mudo e desligar/reiniciar com confirmação na 1.7.0; seleção da saída implementada após 1.7.0, troca física ainda não validada |
| Configurações nativas de rede/display | Implementadas após 1.7.0; bancada física adicional pendente |
| Apps e armazenamento | Assistente de launchers e pasta de downloads existem; gerenciamento completo pendente |
| Watchdog separado e Recovery | Implementação 1.6.0: recuperação por controle independente do DX12 |
| Atualização com reversão | Implementada após 1.7.0; pacotes verificados, supervisor preservado e Recovery; primeiro pacote compatível publicado na 1.8.0 |
| Provisionamento de conta/login console | Login e bancada física ainda pendentes |
| Suspensão/retomada de jogos arbitrários | Pesquisa; não equivale a Quick Resume |

## Boot e recuperação

O modo console deve ser uma instalação explícita para uma conta dedicada, com saída
de recuperação independente do renderer. Primeiro testar falhas de inicialização,
GPU, atualização e energia; depois habilitar a substituição de shell. O instalador
1.7.0 continua sendo de aplicativo e não muda Winlogon, Explorer, login automático,
UAC, antivírus, HDR, VRR ou afinidade de interrupções.

O [Shell Launcher da Microsoft](https://learn.microsoft.com/en-us/windows/configuration/shell-launcher/)
é o caminho documentado nas edições compatíveis (Enterprise/Education/IoT Enterprise).
A política por usuário [CustomShell](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-admx-winlogon#customshell) é outra opção documentada, também disponível no Pro.
Foi implementada com restauração explícita; isso não equivale à funcionalidade Shell Launcher das edições Enterprise.
A edição e o provisionamento precisam ser verificados para a máquina final.

## Referências de implementação

Funcionamento e validação da Home/menu rápido: [CONSOLE-MENU.md](CONSOLE-MENU.md).

- [GameInput e redistribuível oficial](https://learn.microsoft.com/en-us/gaming/gdk/docs/features/common/input/overviews/input-nuget)
- [Callbacks do GameInput](https://learn.microsoft.com/en-us/gaming/gdk/docs/features/common/input/advanced/input-callbacks)
- [UI Automation e threads MTA](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-threading)
- [WinEvents](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwineventhook)
- [SendInput e UIPI](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput)

Estado detalhado do trabalho após 1.7.0: [SISTEMA-CONSOLE.md](SISTEMA-CONSOLE.md).
