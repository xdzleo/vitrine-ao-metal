//! A presença do Xbox: fazer o perfil dizer que a pessoa está jogando.
//!
//! A REGRA É A DO CONSOLE: abriu o jogo, o perfil mostra o jogo; fechou, para
//! de mostrar. Nada mais. Não há tela, não há opção, não há botão — é uma
//! consequência de apertar A num cartão.
//!
//! COMO O XBOX ENTENDE ISSO, e é a parte que engana quem lê a API de fora: um
//! heartbeat NÃO diz "entrei neste título". Ele AFIRMA O CONJUNTO INTEIRO de
//! títulos em que a conta está presente naquele instante — a última escrita
//! ganha (`plan/bit_by_bit/process_title.rs:356` do xau-core, e a Regra 9 do
//! `ARCHITECTURE.md` de lá). Quem bate só com o título novo derruba a presença
//! de todos os outros. Aqui isso não é um risco, é o desenho: a Vitrine abre um
//! jogo por vez e observa um processo por vez, então afirmar um conjunto de um
//! elemento é exatamente a verdade. Trocar de jogo troca o conjunto, e é o que
//! se quer.
//!
//! POR QUE O HEARTBEAT SE REPETE: o registro do lado do Xbox expira sozinho.
//! Uma batida só faria o perfil mostrar o jogo por alguns minutos e depois
//! parar, com o jogo ainda aberto — o defeito mais chato possível, porque
//! aparece longe de onde foi causado. O período é o mesmo do xau-core,
//! `FARM_PING_INTERVAL_SECS` = 180 s.
//!
//! DIVERGÊNCIA REGISTRADA, e não resolvida porque ninguém mediu: os comentários
//! do xau-core dizem que o TTL do servidor é de ~5 min
//! (`plan/bit_by_bit/presence.rs:30`), enquanto o corpo que vai no fio pede
//! `expiration: 600`, isto é, 10 min (`models/spoofing.rs:14`). Não achei
//! medição de nenhum dos dois. 180 s é seguro nas duas leituras — três batidas
//! de folga contra 5 min, seis contra 10 — e é por isso que o número serve sem
//! que a dúvida precise ser resolvida antes.
//!
//! COMO SE DESLIGA: parando de bater E avisando o Xbox (`Conta::encerrar`). ANTES ERA SÓ
//! PARAR, com medo de o pedido apagar a presença de outro programa, e o perfil seguia
//! dizendo "jogando" por até dez minutos (o prazo que a própria batida pede) depois de o
//! jogo fechar. O pedido vale para o aparelho do token, que é o do Tungsten: nele, a única
//! presença é a que este arquivo pôs. Se ele falhar, o registro vence sozinho, como antes.
//!
//! UMA TAREFA SÓ, SEMPRE A MESMA (`manter`), que olha o que se QUER no perfil (`Querido`: o
//! jogo aberto e a conta) e leva o Xbox até lá. Antes cada comando criava e abortava a sua,
//! e o comando esperava a vez na fila da thread do Xbox: com a conta entrando (a janela do
//! login aberta, as capas baixando), o jogo aberto demorava minutos para aparecer, e o
//! fechado continuava no perfil. Quem muda o jogo agora fala direto com a tarefa.
//!
//! A ORDEM É GARANTIDA porque nada corre em paralelo: o encerrar de um jogo termina antes da
//! batida do seguinte, e não chega depois dela para apagá-la.
//!
//! ONDE ISTO NÃO ALCANÇA: se a Vitrine for fechada com um jogo aberto, ninguém sobra para
//! bater nem para encerrar, e o perfil mostra o jogo até o registro vencer.
//!
//! O REPOUSO É O REQUISITO MAIS DURO DESTE ARQUIVO. Sem jogo aberto (ou sem conta), a tarefa
//! espera uma mudança em `Querido`, sem temporizador nenhum: é o que faz o menu parado
//! custar zero.

use std::sync::Arc;
use std::time::Duration;

/// O período entre batidas, antes do sorteio.
///
/// É o mesmo do xau-core (`xbox::constants::FARM_PING_INTERVAL_SECS`) e vem de
/// lá em vez de ser copiado como número: se o dia em que o TTL do Xbox mudar
/// alguém corrigir o crate, este arquivo acompanha sem ninguém lembrar dele.
pub const BASE_PERIOD: Duration =
    Duration::from_secs(xau_core::xbox::constants::FARM_PING_INTERVAL_SECS);

/// O sorteio abre e fecha em ±15% do período. Trinta por cento de janela.
///
/// POR QUE NÃO BATER EXATAMENTE DE 180 EM 180 SEGUNDOS: um Δt de 180,00 s com
/// variância zero é uma assinatura. Nenhum cliente de Xbox de verdade — console,
/// UWP, nuvem — produz uma serra perfeita, e produzir uma é se identificar como
/// programa. A auditoria do xau-core registra isso em
/// `plan/bit_by_bit/presence.rs:69-78`, e a fórmula aqui é a mesma de lá,
/// linha por linha, para as duas produzirem a mesma distribuição.
const JITTER_PERCENT: u64 = 30;

/// Sorteia o intervalo até a próxima batida.
///
/// Para o período de produção, 180 s, a janela é de 54 s e o resultado cai em
/// [153 s, 207 s) — piso `base − janela/2`, teto `piso + janela`.
///
/// `roll` é um número qualquer de 32 bits; quem o produz está separado de
/// propósito, porque é o que permite testar a conta sem depender de sorte.
///
/// O RESTO DA DIVISÃO ENVIESA, e o viés é irrelevante aqui: 2^32 dividido por
/// 54 000 dá mais de setenta e nove mil ciclos inteiros, então os primeiros
/// milissegundos da janela são sorteados 0,001% mais que os últimos. Isso não é
/// uma chave criptográfica; é o instante de um POST.
pub fn interval(base: Duration, roll: u32) -> Duration {
    let base_ms = base.as_millis().min(u128::from(u64::MAX)) as u64;
    let window_ms = base_ms.saturating_mul(JITTER_PERCENT) / 100;
    let floor_ms = base_ms.saturating_sub(window_ms / 2);
    // `max(1)` no divisor evita o pânico do resto por zero quando o período é
    // zero; o `max` no fim é a garantia de que nenhum erro de configuração vira
    // laço ocupado. Nada disso acontece com o período de produção — é rede de
    // segurança para o dia em que alguém passar um período calculado.
    let offset = u64::from(roll) % window_ms.max(1);
    Duration::from_millis(floor_ms.saturating_add(offset).max(1))
}

/// Por que o Xbox não aceitou. Cada motivo pede uma espera diferente (ver `manter`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Falha {
    /// O token venceu: só uma conta renovada resolve, e quem ouve o aviso a renova.
    Vencida,
    /// A conta não pode dizer presença (a do login por código leva 403 aqui).
    Recusada,
    /// A rede, o serviço fora, o limite de pedidos.
    Rede(String),
}

/// O futuro de um pedido ao serviço. Em `Box` porque um traço com `async fn` não garante
/// `Send`, e uma alocação a cada três minutos não pesa.
pub type Futuro<'a> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), Falha>> + Send + 'a>>;

/// Uma conta que sabe dizer e desdizer a presença. É um traço para `manter` ser testado sem
/// conta, sem rede e sem sorte.
pub trait Conta: Send + Sync + 'static {
    fn xuid(&self) -> &str;
    fn bater(&self, title_id: u64) -> Futuro<'_>;
    fn encerrar(&self) -> Futuro<'_>;
}

/// O que o perfil deve mostrar: o jogo aberto, na conta conectada.
pub struct Querido<C> {
    jogo: Option<u64>,
    conta: Option<Arc<C>>,
}

impl<C> Clone for Querido<C> {
    fn clone(&self) -> Self {
        Self { jogo: self.jogo, conta: self.conta.clone() }
    }
}

/// Por onde se diz o que o perfil deve mostrar. Não bloqueia nem fala com a rede.
pub struct Presenca<C>(tokio::sync::watch::Sender<Querido<C>>);

impl<C> Presenca<C> {
    pub fn nova() -> (Self, tokio::sync::watch::Receiver<Querido<C>>) {
        let (tx, rx) = tokio::sync::watch::channel(Querido { jogo: None, conta: None });
        (Self(tx), rx)
    }

    /// O jogo aberto; `None` quando ele fecha. O mesmo de novo não gasta um pedido.
    pub fn jogo(&self, title_id: Option<u64>) {
        let title_id = title_id.filter(|t| *t != 0);
        self.0.send_if_modified(|q| std::mem::replace(&mut q.jogo, title_id) != title_id);
    }

    /// A conta conectada (ou o cliente renovado dela); `None` ao sair.
    pub fn conta(&self, conta: Option<Arc<C>>) {
        self.0.send_modify(|q| q.conta = conta);
    }
}

/// O que aconteceu, para o diário e para renovar a conta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Aviso {
    NoAr(u64),
    Encerrada,
    Falhou(u64, Falha),
}

/// O prazo de cada pedido. O CLIENTE DO XBOX ESPERA ATÉ CINCO MINUTOS por uma resposta (é o
/// que as listas grandes precisam) e tenta quatro vezes: uma conexão morta segurava a batida
/// por mais tempo do que o registro dura, e o jogo sumia do perfil com ele ainda aberto.
const PRAZO: Duration = Duration::from_secs(30);

/// Leva o perfil até o `Querido` e o mantém lá, até a outra ponta ser largada.
///
/// A PRIMEIRA BATIDA É IMEDIATA. A QUE FALHA É REPETIDA LOGO (15, 30 e depois 60 s, com o
/// período de 180): esperar o período inteiro, duas falhas seguidas já deixavam o registro
/// vencer. A conta que o Xbox recusa é perguntada só de meia em meia hora.
pub async fn manter<C, R, A>(
    mut quer: tokio::sync::watch::Receiver<Querido<C>>,
    base: Duration,
    mut dado: R,
    avisar: A,
) where
    C: Conta,
    R: FnMut() -> u32 + Send,
    A: Fn(Aviso) + Send,
{
    // De quem é a presença que está (ou pode estar) no ar.
    let mut no_ar: Option<Arc<C>> = None;
    let mut falhas = 0u32;
    // O último aviso de cada jogo: repetir a mesma falha encheria o diário.
    let mut dito: Option<Aviso> = None;
    loop {
        let agora = quer.borrow_and_update().clone();
        let alvo = agora.jogo.zip(agora.conta.clone());
        if no_ar.as_ref().is_some_and(|c| alvo.as_ref().is_none_or(|(_, nova)| nova.xuid() != c.xuid())) {
            if let Some(velha) = no_ar.take() {
                // O cliente renovado da mesma conta vale mais que o que bateu por último.
                let conta = agora.conta.filter(|c| c.xuid() == velha.xuid()).unwrap_or(velha);
                if let Ok(Ok(())) = tokio::time::timeout(PRAZO, conta.encerrar()).await {
                    avisar(Aviso::Encerrada);
                }
                dito = None;
                falhas = 0;
            }
            // Enquanto isso o jogo ou a conta podem ter mudado.
            continue;
        }
        let Some((titulo, conta)) = alvo else {
            if quer.changed().await.is_err() { return; }
            continue;
        };
        no_ar = Some(conta.clone());
        let fim = tokio::time::timeout(PRAZO, conta.bater(titulo)).await.unwrap_or_else(|_| Err(Falha::Rede("sem resposta".into())));
        let (aviso, espera) = match fim {
            Ok(()) => { falhas = 0; (Aviso::NoAr(titulo), base) }
            Err(falha) => {
                let espera = match falha {
                    Falha::Vencida => base,
                    Falha::Recusada => base * 10,
                    Falha::Rede(_) => { falhas += 1; (base / 12 * (1 << (falhas - 1).min(2))).min(base) }
                };
                (Aviso::Falhou(titulo, falha), espera)
            }
        };
        // A conta vencida é avisada sempre: é o aviso que a renova.
        if matches!(aviso, Aviso::Falhou(_, Falha::Vencida)) || dito.as_ref().is_none_or(|d| std::mem::discriminant(d) != std::mem::discriminant(&aviso) || matches!((d, &aviso), (Aviso::NoAr(a), Aviso::NoAr(b)) if a != b)) {
            avisar(aviso.clone());
        }
        dito = Some(aviso);
        tokio::select! {
            _ = tokio::time::sleep(interval(espera, dado())) => {}
            mudou = quer.changed() => if mudou.is_err() { return; }
        }
    }
}

/// Uma fonte de números para o sorteio, sem dependência nova.
///
/// CONSIDERADO E DESCARTADO: o `OsRng` do `rand_core`, que é o que o xau-core
/// usa. Entraria uma dependência no grafo por quatro bytes a cada três minutos.
/// O que o sorteio precisa é de uma sequência sem período visível, não de
/// imprevisibilidade contra um adversário — o contador de alta resolução da
/// máquina dá a semente, e um misturador de 64 bits (SplitMix64) dá a
/// sequência. Duas execuções nunca começam no mesmo lugar porque o contador
/// nunca vale o mesmo.
pub struct Dado(u64);

impl Dado {
    pub fn novo() -> Self {
        // A constante é a proporção áurea em 64 bits, a mesma que o SplitMix64
        // usa como passo: ela espalha sementes vizinhas, que é o caso aqui —
        // dois processos abertos no mesmo segundo têm contadores próximos.
        Self(crate::input::qpc() ^ 0x9E37_79B9_7F4A_7C15)
    }

    /// Sob semente conhecida, para o teste medir a sequência e não a sorte.
    #[cfg(test)]
    pub fn semeado(seed: u64) -> Self {
        Self(seed)
    }

    pub fn rolar(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        // Os 32 bits de cima: os de baixo do SplitMix64 são os de qualidade
        // mais baixa, e o resto da divisão lá em cima usa justamente eles.
        ((z ^ (z >> 31)) >> 32) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// O intervalo tem que CAIR NA JANELA e tem que VARIAR.
    ///
    /// O QUE ESTE TESTE PEGA: uma implementação que devolve o período cru — o
    /// caso mais provável, porque ela funciona perfeitamente e só é detectável
    /// por quem estiver olhando o tráfego. Uma serra de 180,00 s com variância
    /// zero é a assinatura que o jitter existe para não deixar. Pega também o
    /// piso calculado errado (`base` em vez de `base − janela/2`), que
    /// deslocaria a janela inteira para [180 s, 234 s) e passaria do TTL de 5
    /// min sozinho no pior sorteio.
    #[test]
    fn o_intervalo_fica_na_janela_e_varia() {
        let base = Duration::from_secs(180);

        assert_eq!(
            interval(base, 0),
            Duration::from_secs(153),
            "o menor sorteio tem que ser o piso: 180 - 54/2"
        );

        let mut dado = Dado::semeado(1);
        let mut distintos = std::collections::HashSet::new();
        for _ in 0..200 {
            let escolhido = interval(base, dado.rolar());
            assert!(
                escolhido >= Duration::from_secs(153) && escolhido < Duration::from_secs(207),
                "{escolhido:?} saiu da janela [153 s, 207 s)"
            );
            distintos.insert(escolhido);
        }
        assert!(
            distintos.len() > 150,
            "duzentos sorteios deram so {} valores distintos — isto e uma serra, \
             que e exatamente a assinatura que o jitter existe para evitar",
            distintos.len()
        );
    }

    /// Período zero não pode virar sono de duração zero.
    ///
    /// O QUE ESTE TESTE PEGA: o laço ocupado. Com `window` zero, o resto da
    /// divisão entra em pânico por divisão por zero, e sem o `max(1)` no fim o
    /// sono seria instantâneo — uma thread queimando um núcleo inteiro, que é o
    /// oposto exato do requisito de repouso deste programa.
    #[test]
    fn periodo_degenerado_nao_vira_laco_ocupado() {
        assert!(interval(Duration::ZERO, 0) >= Duration::from_millis(1));
        assert!(interval(Duration::ZERO, u32::MAX) >= Duration::from_millis(1));
    }

    /// O que chegou ao Xbox de mentira, na ordem: "xuid:título" ou "xuid:fim".
    type Fio = Arc<Mutex<Vec<String>>>;

    struct Falsa {
        xuid: &'static str,
        fio: Fio,
        falha: Option<Falha>,
        demora: Duration,
    }

    impl Conta for Falsa {
        fn xuid(&self) -> &str { self.xuid }
        fn bater(&self, title_id: u64) -> Futuro<'_> {
            Box::pin(async move {
                tokio::time::sleep(self.demora).await;
                self.fio.lock().unwrap().push(format!("{}:{title_id}", self.xuid));
                self.falha.clone().map_or(Ok(()), Err)
            })
        }
        fn encerrar(&self) -> Futuro<'_> {
            Box::pin(async move {
                tokio::time::sleep(self.demora).await;
                self.fio.lock().unwrap().push(format!("{}:fim", self.xuid));
                Ok(())
            })
        }
    }

    fn conta(xuid: &'static str, fio: &Fio, falha: Option<Falha>) -> Option<Arc<Falsa>> {
        Some(Arc::new(Falsa { xuid, fio: fio.clone(), falha, demora: Duration::ZERO }))
    }

    /// Roda `f` com a tarefa no ar e período de `base` ms; devolve o fio e os avisos.
    fn com_tarefa<F: std::future::Future<Output = ()>>(base: u64, f: impl FnOnce(Presenca<Falsa>, Fio) -> F) -> (Vec<String>, Vec<Aviso>) {
        let (fio, avisos): (Fio, Arc<Mutex<Vec<Aviso>>>) = Default::default();
        runtime().block_on(async {
            let (p, rx) = Presenca::nova();
            let mut dado = Dado::semeado(7);
            let a = avisos.clone();
            let tarefa = tokio::spawn(manter(rx, Duration::from_millis(base), move || dado.rolar(), move |x| a.lock().unwrap().push(x)));
            f(p, fio.clone()).await;
            // A outra ponta foi largada: a tarefa acaba sozinha, sem ficar batendo.
            tokio::time::timeout(Duration::from_secs(5), tarefa).await.expect("a tarefa não acabou").unwrap();
        });
        let r = (fio.lock().unwrap().clone(), avisos.lock().unwrap().clone());
        r
    }

    async fn espera(ms: u64) { tokio::time::sleep(Duration::from_millis(ms)).await }

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime de teste")
    }

    #[test]
    fn abre_mostra_na_hora_e_fecha_encerra_na_hora() {
        let (fio, avisos) = com_tarefa(600_000, |p, fio| async move {
            p.conta(conta("ana", &fio, None));
            espera(20).await;
            assert!(fio.lock().unwrap().is_empty(), "sem jogo aberto, nada sai");
            p.jogo(Some(1));
            p.jogo(Some(1));
            espera(20).await;
            // Aberto de novo sem fechar: o mesmo título não gasta outro pedido.
            p.jogo(Some(1));
            espera(20).await;
            assert_eq!(*fio.lock().unwrap(), ["ana:1"]);
            p.jogo(None);
            espera(20).await;
        });
        assert_eq!(fio, ["ana:1", "ana:fim"]);
        assert_eq!(avisos, [Aviso::NoAr(1), Aviso::Encerrada]);
    }

    /// O registro do Xbox vence: com o jogo aberto, a batida se repete.
    #[test]
    fn com_o_jogo_aberto_a_batida_se_repete() {
        let (fio, avisos) = com_tarefa(40, |p, fio| async move {
            p.conta(conta("ana", &fio, None));
            p.jogo(Some(1));
            espera(300).await;
        });
        assert!(fio.len() >= 3, "{fio:?}");
        assert_eq!(avisos, [Aviso::NoAr(1)], "repetir não enche o diário");
    }

    /// O encerrar demora mais que a pessoa: o jogo seguinte abre antes de ele acabar, e o
    /// pedido do primeiro não pode chegar depois da batida do segundo.
    #[test]
    fn fechar_e_abrir_outro_logo_termina_no_outro() {
        let (fio, _) = com_tarefa(600_000, |p, fio| async move {
            p.conta(Some(Arc::new(Falsa { xuid: "ana", fio, falha: None, demora: Duration::from_millis(40) })));
            p.jogo(Some(1));
            espera(80).await;
            p.jogo(None);
            espera(10).await;
            p.jogo(Some(2));
            espera(200).await;
        });
        assert_eq!(fio, ["ana:1", "ana:fim", "ana:2"]);
    }

    /// Trocar de jogo sem fechar troca o conjunto inteiro; trocar de conta encerra a antiga,
    /// que ficava dizendo "jogando" até vencer; sair da conta também.
    #[test]
    fn a_conta_que_sai_nao_fica_jogando() {
        let (fio, _) = com_tarefa(600_000, |p, fio| async move {
            // O jogo abriu antes de a conta entrar.
            p.jogo(Some(1));
            espera(10).await;
            p.conta(conta("ana", &fio, None));
            espera(20).await;
            p.jogo(Some(2));
            espera(20).await;
            p.conta(conta("bia", &fio, None));
            espera(20).await;
            p.conta(None);
            espera(20).await;
        });
        assert_eq!(fio, ["ana:1", "ana:2", "ana:fim", "bia:2", "bia:fim"]);
    }

    /// Falha de rede não desiste e insiste antes do período inteiro (aqui, de 600 ms).
    #[test]
    fn falha_de_rede_insiste_logo() {
        let (fio, avisos) = com_tarefa(600, |p, fio| async move {
            p.conta(conta("ana", &fio, Some(Falha::Rede("caiu".into()))));
            p.jogo(Some(1));
            espera(400).await;
        });
        assert!(fio.len() >= 3, "{fio:?}");
        assert_eq!(avisos, [Aviso::Falhou(1, Falha::Rede("caiu".into()))], "a mesma falha é dita uma vez");
    }

    /// O token vencido pede a renovação, e a conta renovada bate na hora, sem esperar.
    #[test]
    fn conta_vencida_volta_com_o_cliente_novo() {
        let (fio, avisos) = com_tarefa(600_000, |p, fio| async move {
            p.conta(conta("ana", &fio, Some(Falha::Vencida)));
            p.jogo(Some(1));
            espera(20).await;
            p.conta(conta("ana", &fio, None));
            espera(20).await;
        });
        assert_eq!(fio, ["ana:1", "ana:1"], "a mesma conta não encerra nada");
        assert_eq!(avisos, [Aviso::Falhou(1, Falha::Vencida), Aviso::NoAr(1)]);
    }

    /// Zero é o "não sei" da biblioteca: nunca vira presença.
    #[test]
    fn titulo_zero_nao_e_jogo() {
        let (fio, _) = com_tarefa(600_000, |p, fio| async move {
            p.conta(conta("ana", &fio, None));
            p.jogo(Some(0));
            espera(20).await;
        });
        assert!(fio.is_empty());
    }
}
