# Vitrine 1.8.2 — Downloads, Clássicos e retorno ao console

- Torrent interno para magnet e URL `.torrent`, com fila, progresso,
  pausa/retomada e transporte separado sem terminal.
- Real-Debrid: validação da chave, proteção DPAPI, renovação OAuth,
  correções para links de hospedagem e arquivos `.torrent`.
- Configuração de DuckStation, PCSX2, RPCS3, Xenia e Ryujinx pelo controle;
  navegador de arquivos e importação de Clássicos instalados.
- Retomar seleciona a janela principal e confirma a ativação. A Vitrine
  permanece atrás do jogo e reage ao término sinalizado do processo.
- B repetido não encerra; minimizar e fechar acidentalmente ficam bloqueados.
  **Configurações → Sistema → Encerrar Vitrine** continua disponível.
- Avisos próprios expiram em 15 segundos. Diálogos de falha reconhecidos da
  sessão recebem fechamento após esse prazo, com validação do processo alvo.
- Renderização DX12/BC7 e carregamento DirectStorage preservados; testes
  de interface em 4K sem mostrar janelas nem tomar o controle do desktop.

## Instalar

Use **Vitrine-1.8.2-Setup.exe**. Inclui runtime de torrent, licenças e fontes
correspondentes, documentação, componentes DirectStorage e auxiliares.
O instalador mantém Program Files, atalhos, Registro e desinstalador.
O pacote Dashboard é destinado ao atualizador integrado, com supervisor 1.8.0+.

## Verificação

261 testes Rust aprovados. Transferências locais reais por magnet e `.torrent` conferidas por SHA256,
incluindo pausa/retomada. Protocolo Real-Debrid validado com servidor local,
sem expor credenciais a hosts externos e interrompendo requisições após 401.
Perfis dos cinco emuladores testados com executáveis descartáveis ocultos;
navegador e teclados de configuração exercitados pelos comandos do controle.

A chave Real-Debrid disponível respondeu 401; download Premium real ainda
depende de chave válida. Não foram iniciados jogos comerciais nem medidos
controle físico → pixel. As telas protegidas do Windows continuam sob controle do sistema operacional.

[Downloads e Clássicos](DOWNLOADS-CLASSICOS.md) · [Evidências e pendências](PENDENCIAS-CONSOLE.md)
