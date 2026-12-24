# Configurações para o sofá

As onze categorias usam uma tela própria, fundo discreto, tipografia sem serifa,
ícones consistentes e contraste de foco para leitura na televisão. Os submenus
de tela, rede, armazenamento, inicialização, atualizações, áudio e Clássicos
compartilham o mesmo acabamento. O teclado de configuração acompanha a paleta.

- Cima/baixo percorrem a coluna em foco.
- A ou direita entram nas opções da categoria, sem executar a primeira ação.
- A executa a opção. X mantém o atalho da segunda ação dentro das opções.
- B ou esquerda voltam às categorias. Outro B volta à biblioteca; não encerra.
- LB/RB mudam de categoria. Os botões PlayStation correspondentes aparecem
  automaticamente ou conforme a preferência escolhida.
- Alternadores mostram o estado atual; a escolha do controle usa seleção única.
- Controle e aparelhos também oferece **Jogo da TV sem foco**, desligado inicialmente.
  Em duas telas, permite que jogos com perfil continuem lendo o controle enquanto
  a outra pessoa usa o PC. Consulte [Duas telas](DUAS-TELAS.md) para os perfis e limites.
- Conta Xbox mantém retrato, gamertag, Gamerscore e informação honesta sobre a
  validade da sessão. O método atual não fornece uma data de expiração.

## Implementação

`settings_screen.rs` gera a mesma lista de instâncias do renderer DX12. Os
ícones de sistema vêm da fonte instalada Segoe Fluent Icons, com fallback
Segoe MDL2 Assets no Windows 10. Apenas os pictogramas utilizados são preparados
uma vez no atlas de texto existente. Não há textura extra de ícones, dependência
de rede, efeito de blur nem rasterização de fontes durante a navegação.

Os símbolos coloridos dos controles continuam sendo as imagens originais do
Steam Input já distribuídas com suas referências. Os pictogramas de configuração
não se apresentam como marcas oficiais da Sony ou do Xbox.

O relógio usa o prazo do próximo minuto e o repouso orientado a eventos existente.
Confirmar um ajuste deixou de refiltrar desnecessariamente a biblioteca oculta.
Caminhos, nomes e avisos longos são limitados à coluna sem alocação de strings
para abreviação. Capas e DirectStorage continuam no caminho existente.

## Referências de design e implementação

- [PlayStation: configurações de acessibilidade](https://www.playstation.com/en-gb/support/hardware/ps5-accessibility-settings/)
- [Xbox: personalização da Home e opções do console](https://news.xbox.com/en-us/2025/05/16/xbox-insiders-get-new-ways-to-personalize-home/)
- [Microsoft: fonte Segoe Fluent Icons e mapeamento dos símbolos](https://learn.microsoft.com/en-us/windows/apps/design/iconography/segoe-fluent-icons-font)

## Verificação reproduzível

`scripts/settings-console-smoke.py` renderiza todas as categorias e opções em
4K e usa os tratadores reais do controle para testar campos, alternadores,
preferência de botões, submenus e retorno. O perfil é isolado, todas as janelas
ficam ocultas e o teste falha se alguma toma o primeiro plano. Operações de conta,
launchers reais e recuperação não são disparadas nesse teste visual.

`--bench-settings 10000` mede a montagem das nove categorias em 3840×2160,
sem janela nem rede. Informa mediana/p95 de CPU, quantidade de instâncias e
amostras por seção. Não mede GPU, polling de controle ou resposta física do monitor.

Os testes Rust conferem navegação, retorno, pictogramas não vazios e limites dos
elementos com textos longos em 720p, 1080p e 4K. A resolução normal do aplicativo
continua sendo a do monitor; a bancada de 720p é um teste de compatibilidade.

### Medição desta versão

90.000 montagens em 4K (10.000 por categoria), executável de produção:
medianas de 13,7 a 15,7 µs e p95 de 14,7 a 16,7 µs. De 362 a 504 instâncias
por tela. Não há comparação equivalente da tela anterior nesta bancada;
portanto esses números não são apresentados como ganho percentual.
