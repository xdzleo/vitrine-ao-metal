# Vitrine 1.4.0

## Setup para Windows

`Vitrine-1.4.0-Setup.exe` instala em Program Files, cria atalhos, registra o
aplicativo e o desinstalador no Windows e inclui os componentes necessários.
A dashboard de produção usa o subsistema Windows GUI, sem terminal. O auxiliar
Steam também inicia oculto. Atualização e desinstalação preservam os dados do usuário.

## Sessão de console

- Retorno à dashboard pelo botão central Xbox/PS, com detecção de borda.
- Retomar a mesma sessão; indicação do jogo ativo no cartão, ficha e rodapé.
- Encerramento da sessão anterior antes de lançar outro título, usando handles
  dos processos acompanhados e identificação dos filhos do lançador.
- Retorno ao menu quando o jogo termina; serviços continuam ativos com a janela minimizada.

## Conquistas durante o jogo

- Janela DX12/DirectComposition sem ativação nem captura de entrada.
- Tema padrão do Hydra, com suas artes originais, Noto Sans e a imagem real
  obtida nos metadados Steam/Xbox. Recursos e licenças têm origem documentada.
- O estado inicial é referência: conquistas históricas não disparam notificações.
- Ponte Steam → Xbox associada à conta e ao título. Respostas parciais não
  marcam todas as conquistas como obtidas; confirmação exige leitura do servidor.

## Validação e limites

179 testes automatizados passaram. A instalação em Program Files, registro
HKLM, atalhos, atualização, abertura em 4K e desinstalação foram exercitados
com uma identidade de teste separada. Os hashes dos 18 arquivos do aplicativo
foram conferidos antes e depois de reinstalar, preservando os dados de teste.
O teste Win32 de sessão usa dois jogos simulados, sem modificar conquistas
ou encerrar jogos reais. A captura de notificação em 4K usa uma imagem real
de conquista como prévia, sem afirmar que a conquista foi desbloqueada.

Pressões físicas em todos os modelos de controle e desbloqueio real de conta
Xbox não foram testados nesta revisão. A ponte requer uma correspondência
inequívoca e suporte do serviço; não cobre todo jogo/repack. Sobreposição externa
não é garantida em tela cheia exclusiva. O pacote usa AVX2 e LTO; esta build
não usa PGO, e os números históricos do README não são novos benchmarks dela.
O Setup não possui assinatura Authenticode própria.
