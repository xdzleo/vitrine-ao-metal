# Vitrine v1.3.0

Esta versão corrige a grade que invadia o cabeçalho ao voltar de um jogo e
rolar a biblioteca, melhora a interface em 4K e inclui os botões coloridos de
Xbox e PlayStation.

## Interface e controles

- Ícones coloridos originais do Steam Input, distribuídos pela Valve, com
  seleção Automático / Xbox / PlayStation em Ajustes → Controle.
- Renderização na resolução ativa do monitor, incluindo 3840×2160, com
  espaçamentos e botões ajustados para acompanhar as fontes em 4K.
- Recorte de capas, nomes e bordas dentro da grade; abrir uma ficha, voltar
  e rolar não pinta mais sobre o cabeçalho e os filtros.
- Configurações reorganizadas, novo emblema e ícone incorporado ao executável.
- Correções de navegação, mapeamento Sony e seleção do slot XInput ativo.

## Biblioteca, perfil e conquistas

- A biblioteca mostra instalações detectadas; o histórico Xbox permanece
  como referência para perfil, conquistas e presença. O catálogo fica separado.
- Pacotes Xbox conhecidos pela integração usam o identificador de aplicativo
  registrado no Windows para abrir. Uma pasta/instalação ausente não cria cartão.
- Correções na gamertag, foto e gamerscore, preservando campos de respostas
  parciais e associando o perfil ao usuário correto.
- Ícones de conquistas Steam e Xbox usam os dados disponíveis dos respectivos
  serviços/caches; respostas de outro jogo não sobrescrevem a ficha aberta.

## Instalação

Baixe `vitrine-1.3.0-windows-x64.zip`, extraia **todo** o conteúdo e execute
`vitrine.exe`. Mantenha `steam_achievements.exe`, as duas DLLs do DirectStorage
e a pasta `assets` junto do executável. Configurações e caches continuam no
perfil do usuário, fora da pasta do pacote.

Build Windows x64 para CPU x86-64-v3/AVX2, DirectX 12, LTO e PGO. As artes
da interface ficam residentes em BC7; os controles usam um atlas de 512 KiB.

## Validação e limites

173 testes automatizados passaram nesta revisão. A interface foi conferida
em capturas DX12 a 3840×2160, incluindo Xbox/PlayStation, Ajustes, Downloads e
ficha de jogo. Uma chamada de desenho por quadro foi mantida nessas capturas.

A descoberta Xbox não é um scanner universal de todos os jogos Microsoft
Store. Imagens de conquistas dependem dos dados disponíveis. Não foi feito um
novo teste físico com controle PlayStation nem uma transferência Real-Debrid
de ponta a ponta para esta release. Não há motor de torrent local embarcado.
