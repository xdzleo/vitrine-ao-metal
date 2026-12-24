# Atualizações do painel

O controle abre **Settings → Sistema → Atualizações**. É possível buscar uma
versão, salvar/remover a chave de acesso ao repositório privado, baixar o pacote,
reiniciar para aplicar e voltar à versão anterior. Aplicação e reversão exigem
confirmação e ficam bloqueadas durante um jogo.

A chave é um token GitHub com acesso de **leitura de Contents** somente ao
repositório Vitrine. O teclado do controle mascara o texto. A credencial fica
protegida por DPAPI para a conta Windows atual; não vai para logs, URLs ou pacote.
Remover a chave local não revoga o token no GitHub.

Não há consulta periódica em repouso. Rede, descompactação, hashes e gravação em
disco ficam na thread de sistema, fora do loop DX12. A tela recebe progresso
limitado a quatro atualizações por segundo durante o download.

## Instalação e recuperação

- O Setup instala o supervisor estável em Program Files. Atualizações do painel
  ficam em AppData/Local/Vitrine/updates/versions, uma pasta por versão/pacote.
- Slots por usuário nunca são executados com token de administrador. Se o supervisor
  estiver elevado, abre somente a instalação original de Program Files.
- O pacote preserva a instalação original, não substitui o supervisor, não cria
  serviço privilegiado e não solicita elevação para atualizar o painel.
- A API do repositório fornece o SHA-256 do asset. O download precisa bater com
  esse digest; cada arquivo extraído também precisa bater com o manifesto.
  Isso verifica integridade e origem via HTTPS/GitHub; **não é assinatura Authenticode**.
- Arquivos extras, caminhos absolutos, diretórios ascendentes, ADS, nomes
  reservados, links, duplicatas, versões incompatíveis e tamanhos fora dos
  limites são recusados.
- Um registro atômico escolhe a versão e guarda a anterior. O supervisor valida
  a abertura e os sinais de vida antes de confirmar a versão.
- Falha de execução ou travamento durante a primeira abertura volta à anterior.
  Interromper o supervisor durante essa validação também provoca reversão na
  abertura seguinte. O teste simula o encerramento do processo, não corte físico
  de energia do NVMe.
- A recuperação independente oferece **Sistema → Versão anterior**. Ela funciona
  mesmo se o renderer do painel estiver quebrado.
- Um Setup mais recente prevalece sobre versões adicionais mais antigas.
  Alterações no supervisor, redistribuíveis ou protocolo exigem novo Setup.

Dados de biblioteca, contas, configurações e saves não são revertidos. Mudanças
incompatíveis no formato desses dados precisam de migração que preserve leitura
pela versão anterior; o mecanismo não torna migrações destrutivas reversíveis.
Os slots e pacotes ficam no disco; coleta automática de versões antigas ainda
não está implementada.

## Publicação

Construir o Setup com scripts/build-installer.py gera um diretório payload
com BUILD.json. A partir dele:

~~~powershell
python scripts/build-dashboard-package.py artifacts/releases/VERSAO/payload --minimum-supervisor VERSAO_MINIMA --output artifacts/releases/VERSAO/Vitrine-VERSAO-Dashboard.zip
~~~

Publicar esse ZIP na mesma release vVERSAO, além do Setup. Sem esse asset, a UI
explica que a versão exige Setup. Não embutir token de desenvolvedor no cliente.
A primeira versão que contém este mecanismo precisa ser instalada pelo Setup;
o supervisor antigo da 1.7.0 não implementa atualização por slots.

## Validação local

- scripts/update-recovery-smoke.py: processos reais e executáveis descartáveis;
  falha, travamento, erro de criação, confirmação de versão saudável e interrupção
  do supervisor. Perfis isolados, sem alterar a instalação real.
- Testes Rust: pacote corrompido, hashes, caminhos de Windows, bloqueio concorrente,
  referência corrompida, reversão e proteção DPAPI.
- scripts/system-panel-smoke.py: tela 4K, navegação pelos comandos do controle,
  teclado mascarado, ações de download e confirmação/cancelamento.
- O download completo de uma release privada nova ainda depende da publicação
  do primeiro pacote compatível. Não foi apresentado como download real concluído.

Referências: [assets do GitHub](https://docs.github.com/en/rest/releases/assets),
[digests de releases](https://github.blog/changelog/2025-06-03-releases-now-expose-digests-for-release-assets/),
[DPAPI por usuário](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata).
