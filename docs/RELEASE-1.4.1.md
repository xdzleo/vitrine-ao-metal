# Vitrine 1.4.1

Ajustes → Xbox agora mostra o estado da sessão e a data/hora local da última
validação bem-sucedida. Os botões Verificar sessão e Conectar novamente podem
ser usados pelo controle. A verificação consulta o Xbox com a credencial
atual, exige a mesma identidade e tem limite de 15 segundos; não desbloqueia
conquistas nem cria consulta periódica no laço de desenho.

## Limite da data de expiração

O login atual captura do aplicativo Xbox uma autorização XBL3.0 já emitida.
Esse caminho não recebe `NotAfter`, metadado de expiração da resposta XSTS.
Portanto, a tela informa **Não informada pelo login atual**. A hora da última
validação não é convertida em uma previsão de vencimento e não se assume uma
validade fixa de quatro, vinte e quatro horas ou qualquer outro prazo.

A data precisa exige que a Vitrine receba os metadados da emissão XSTS em um
fluxo de autenticação próprio. Isso não está implementado nesta versão.
Referência: [Microsoft — chamadas aos serviços Xbox](https://learn.microsoft.com/en-us/gaming/gdk/docs/services/fundamentals/s2s-auth-calls/s2s-calls/live-title-service-calls-xbox-live).

Uma falha de rede aparece como verificação indisponível, sem fingir que o token
expirou. Uma credencial recusada ou que pertence a outra conta exige reconexão.
Não há token bruto no estado da interface nem na documentação.

O Setup mantém o destino em Program Files, os atalhos, o Registro e o aplicativo
sem console. Atualizar preserva contas, configurações, downloads e jogos.

## Validação

182 testes passaram. Cobrem transições de estado, preservação da última validação em falha
de rede e rejeição de identidade divergente. Capturas DX12 conferem a nova
seção em 1280×720 e 3840×2160. Os estados das capturas são demonstrativos;
não foi forçada uma expiração de credencial real para testar a interface.
