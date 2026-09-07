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
//! COMO SE DESLIGA: parando de bater, e só. NUNCA pelo `DELETE` que o
//! `stop_heartbeat` faz. O endpoint de DELETE não tem escopo — ele apaga TODA a
//! presença do xuid, inclusive a que outro programa da máquina tenha
//! registrado (`plan/bit_by_bit/presence.rs:26-35` do xau-core diz isso com
//! todas as letras, e o sidecar do Hydra tomou a mesma decisão). Parar de bater
//! deixa a entrada morrer pelo TTL do servidor, que é o mecanismo que o Xbox
//! oferece para exatamente isto.
//!
//! ONDE ISTO NÃO ALCANÇA, dito antes que alguém descubra sozinho: se a Vitrine
//! for fechada com um jogo aberto, o processo morre e ninguém para de bater
//! porque ninguém sobrou para bater. O perfil fica mostrando o jogo até o TTL
//! reapar — no pior caso alguns minutos. É a mesma limitação aceita que o
//! xau-core registra em `dispatch.rs:1217`, e o preço de consertá-la seria um
//! gancho de saída que dispara rede na hora de fechar.
//!
//! O REPOUSO É O REQUISITO MAIS DURO DESTE ARQUIVO. Um laço que acorda de três
//! em três minutos é aceitável enquanto há jogo aberto — a máquina está rodando
//! um jogo, três batidas por hora não existem perto disso. Com o menu parado e
//! nenhum jogo aberto, ele não pode existir de jeito nenhum. Por isso a tarefa
//! não é criada na abertura e depois "desligada por uma bandeira": ela é criada
//! quando o jogo abre e ABORTADA quando ele fecha. Sem tarefa não há
//! temporizador registrado, e sem temporizador o runtime do tokio estaciona as
//! threads dele sem prazo — que é o único jeito de custar zero de verdade.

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

/// Uma batida contra o serviço, isolada atrás de um traço.
///
/// POR QUE UM TRAÇO E NÃO O CLIENTE DIRETO: o laço abaixo é a parte que precisa
/// de teste — repetir, sobreviver a falha, parar quando mandam parar — e testar
/// isso contra o Xbox de verdade seria um teste que depende de conta, de rede e
/// de sorte, ou seja, um teste que ninguém roda. Com o traço, o teste conta
/// batidas de mentira e o comportamento medido é o mesmo.
///
/// O futuro é embrulhado em `Box` porque um traço com `async fn` não garante
/// `Send`, e sem `Send` a tarefa não pode ser criada no runtime de várias
/// threads. UMA ALOCAÇÃO A CADA 180 SEGUNDOS não é o laço do quadro; a regra de
/// não alocar é sobre o que roda entre dois pixels.
pub trait Batida: Send + 'static {
    fn bater(&self, title_id: u64) -> Futuro<'_>;
}

/// O futuro que uma batida devolve. Erro vira texto: quem o recebe só o
/// registra, e carregar o tipo de erro do `xau-core` até aqui obrigaria o teste
/// a construir um.
pub type Futuro<'a> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send + 'a>>;

/// Bate agora e continua batendo até alguém abortar a tarefa.
///
/// A PRIMEIRA BATIDA É IMEDIATA, e é a diferença entre a presença aparecer
/// quando o jogo abre e aparecer três minutos depois. O sono vem DEPOIS da
/// batida, nunca antes.
///
/// FALHA NÃO ENCERRA O LAÇO. Uma queda de rede de dez segundos não pode
/// desligar a presença pelo resto da partida: a batida seguinte reconstrói o
/// registro, e no pior caso o perfil fica alguns minutos sem mostrar o jogo.
/// Sair do laço no primeiro erro trocaria um problema passageiro por um
/// permanente, e sem nada na tela dizendo por quê. É o mesmo contrato do
/// xau-core (`plan/bit_by_bit/presence.rs:49-52`).
///
/// NÃO HÁ RECUO PROGRESSIVO aqui de propósito: o recuo já existe uma camada
/// abaixo, no transporte do `xau-core` (`xbox/client/retry.rs`, quatro
/// tentativas com espera dobrando). Um segundo recuo por cima esticaria o
/// intervalo além do TTL e derrubaria a presença justamente quando a rede
/// estivesse ruim — que é quando ela precisa insistir.
pub async fn laco<B, R>(batida: B, title_id: u64, base: Duration, mut dado: R)
where
    B: Batida,
    R: FnMut() -> u32 + Send,
{
    loop {
        if let Err(erro) = batida.bater(title_id).await {
            // Sai na saída padrão e não na faixa de estado: a janela está
            // minimizada durante o jogo inteiro, então publicar isso acordaria
            // o laço de desenho para escrever um texto que ninguém está vendo.
            eprintln!("presence: a batida do titulo {title_id} falhou: {erro}");
        }
        tokio::time::sleep(interval(base, dado())).await;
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

/// Algo que se aborta. É o que a vigia sabe fazer com uma tarefa.
///
/// POR QUE UM TRAÇO E NÃO `JoinHandle` DIRETO: `JoinHandle` só existe dentro de
/// um runtime, e a vigia é justamente a parte que precisa de teste sem runtime.
pub trait Abortavel {
    fn abortar(&self);
}

impl Abortavel for tokio::task::JoinHandle<()> {
    fn abortar(&self) {
        self.abort();
    }
}

/// De quem é a presença que está no ar, e a tarefa que a sustenta.
///
/// POR QUE ISTO NÃO É SÓ UM `Option`: a armadilha aqui é silenciosa e cara.
/// Largar um `JoinHandle` do tokio NÃO para a tarefa — solta ela. Um `take()`
/// distraído na troca de jogo deixaria dois laços batendo para sempre: o
/// dobro de despertares com o menu parado, e o título antigo sendo afirmado de
/// volta a cada três minutos por cima do novo. Aqui não há como largar sem
/// abortar, porque quem troca e quem para é a mesma função.
pub struct Vigia<T: Abortavel> {
    atual: Option<(u64, T)>,
}

impl<T: Abortavel> Default for Vigia<T> {
    fn default() -> Self {
        Self { atual: None }
    }
}

impl<T: Abortavel> Vigia<T> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Passa a sustentar este título, abortando o que sustentava antes.
    ///
    /// SUBSTITUIR É O CERTO, e não acumular: o heartbeat afirma o conjunto
    /// inteiro (ver o topo do arquivo), e a Vitrine observa um processo por
    /// vez. Acumular faria o perfil dizer que a pessoa está jogando o jogo que
    /// ela fechou meia hora atrás.
    pub fn comecar(&mut self, title_id: u64, tarefa: T) {
        self.parar();
        self.atual = Some((title_id, tarefa));
    }

    /// Para de sustentar, abortando a tarefa. Sem nada no ar, não faz nada.
    pub fn parar(&mut self) {
        if let Some((_, tarefa)) = self.atual.take() {
            tarefa.abortar();
        }
    }

    /// Qual título está sendo afirmado agora, se houver.
    pub fn batendo(&self) -> Option<u64> {
        self.atual.as_ref().map(|(id, _)| *id)
    }
}

impl<T: Abortavel> Drop for Vigia<T> {
    /// A thread de trabalho morrendo não pode deixar um laço batendo atrás.
    fn drop(&mut self) {
        self.parar();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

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

    /// Uma batida de mentira que conta quantas vezes foi chamada.
    struct Contador {
        vezes: Arc<AtomicUsize>,
        falha: bool,
    }

    impl Batida for Contador {
        fn bater(&self, _title_id: u64) -> Futuro<'_> {
            self.vezes.fetch_add(1, Ordering::Release);
            let falha = self.falha;
            Box::pin(async move {
                if falha {
                    Err("de mentira".to_string())
                } else {
                    Ok(())
                }
            })
        }
    }

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime de teste")
    }

    /// A primeira batida sai na hora, e o laço continua batendo depois.
    ///
    /// O QUE ESTE TESTE PEGA: dois defeitos que não dão erro nenhum.
    ///
    /// 1. Dormir antes de bater. A presença só apareceria três minutos depois
    ///    de o jogo abrir, e numa partida curta não apareceria nunca.
    /// 2. Bater uma vez e parar. O perfil mostraria o jogo por alguns minutos e
    ///    depois pararia sozinho, com o jogo ainda aberto — o defeito aparece
    ///    longe da causa e ninguém liga um ao outro.
    ///
    /// O período de teste é de 40 ms para o teste levar milissegundos; a conta
    /// do intervalo é a mesma, só a escala muda.
    #[test]
    fn a_primeira_batida_e_imediata_e_o_laco_repete() {
        let vezes = Arc::new(AtomicUsize::new(0));
        let contador = Contador {
            vezes: vezes.clone(),
            falha: false,
        };

        runtime().block_on(async move {
            let mut dado = Dado::semeado(7);
            let tarefa = tokio::spawn(laco(
                contador,
                1234,
                Duration::from_millis(40),
                move || dado.rolar(),
            ));

            // Um respiro só para a tarefa começar: a primeira batida não espera
            // sono nenhum, então ela já tem que ter acontecido aqui.
            tokio::time::sleep(Duration::from_millis(5)).await;
            assert_eq!(
                vezes.load(Ordering::Acquire),
                1,
                "a primeira batida tem que sair antes de qualquer sono"
            );

            /* Com janela de 40 ms, o intervalo cai em [34 ms, 46 ms). Em 150 ms
             * cabem no mínimo três batidas depois da primeira, e no máximo
             * quatro. O teste pede >= 3 no total para não depender do sorteio. */
            tokio::time::sleep(Duration::from_millis(150)).await;
            let repetiu = vezes.load(Ordering::Acquire);
            assert!(
                repetiu >= 3,
                "o laco bateu {repetiu} vezes em 155 ms; ele tinha que repetir"
            );

            tarefa.abort();
        });
    }

    /// Batida que falha não desliga a presença.
    ///
    /// O QUE ESTE TESTE PEGA: um `?` ou um `return` no ramo de erro. Uma queda
    /// de rede de dez segundos desligaria a presença pelo resto da partida, e
    /// nada na tela diria por quê — o jogo continua aberto, o perfil só para de
    /// mostrar. É o defeito que só aparece na casa de quem tem internet ruim.
    #[test]
    fn falha_de_rede_nao_encerra_o_laco() {
        let vezes = Arc::new(AtomicUsize::new(0));
        let contador = Contador {
            vezes: vezes.clone(),
            falha: true,
        };

        runtime().block_on(async move {
            let mut dado = Dado::semeado(11);
            let tarefa = tokio::spawn(laco(
                contador,
                1234,
                Duration::from_millis(40),
                move || dado.rolar(),
            ));
            tokio::time::sleep(Duration::from_millis(155)).await;
            let insistiu = vezes.load(Ordering::Acquire);
            tarefa.abort();
            assert!(
                insistiu >= 3,
                "so {insistiu} tentativas: o laco desistiu na primeira falha"
            );
        });
    }

    /// O laço abortado para de bater de verdade.
    ///
    /// O QUE ESTE TESTE PEGA: a tarefa que sobrevive ao cancelamento. Este é o
    /// defeito proibido deste programa inteiro — com o menu parado e nenhum
    /// jogo aberto, uma thread acordando de três em três minutos para falar com
    /// a rede. E, pior, afirmando que a pessoa está jogando um jogo que ela
    /// fechou.
    #[test]
    fn abortar_para_de_bater() {
        let vezes = Arc::new(AtomicUsize::new(0));
        let contador = Contador {
            vezes: vezes.clone(),
            falha: false,
        };

        runtime().block_on(async move {
            let mut dado = Dado::semeado(13);
            let tarefa = tokio::spawn(laco(
                contador,
                1234,
                Duration::from_millis(20),
                move || dado.rolar(),
            ));
            tokio::time::sleep(Duration::from_millis(60)).await;
            tarefa.abort();
            // Deixa o abortamento acontecer de fato antes de congelar a conta.
            let _ = tarefa.await;
            let quando_parou = vezes.load(Ordering::Acquire);

            tokio::time::sleep(Duration::from_millis(120)).await;
            assert_eq!(
                vezes.load(Ordering::Acquire),
                quando_parou,
                "o laco continuou batendo depois de abortado"
            );
        });
    }

    /// Tarefa de mentira que registra quantas vezes foi abortada.
    struct TarefaFalsa(Arc<AtomicUsize>);

    impl Abortavel for TarefaFalsa {
        fn abortar(&self) {
            self.0.fetch_add(1, Ordering::Release);
        }
    }

    /// Trocar de jogo aborta o laço anterior; parar aborta o atual.
    ///
    /// O QUE ESTE TESTE PEGA: a troca que larga o `JoinHandle` em vez de
    /// abortá-lo. Largar um `JoinHandle` do tokio SOLTA a tarefa em vez de
    /// pará-la, então o sintoma seria dois laços batendo — o dobro de
    /// despertares e o título velho sendo afirmado de volta por cima do novo a
    /// cada três minutos. Nada disso dá erro; dá um perfil que mostra o jogo
    /// errado de vez em quando.
    #[test]
    fn trocar_de_jogo_aborta_o_laco_anterior() {
        let abortos = Arc::new(AtomicUsize::new(0));
        let mut vigia = Vigia::new();

        vigia.comecar(111, TarefaFalsa(abortos.clone()));
        assert_eq!(vigia.batendo(), Some(111));
        assert_eq!(abortos.load(Ordering::Acquire), 0);

        vigia.comecar(222, TarefaFalsa(abortos.clone()));
        assert_eq!(
            abortos.load(Ordering::Acquire),
            1,
            "trocar de jogo tinha que abortar o laco do jogo anterior"
        );
        assert_eq!(
            vigia.batendo(),
            Some(222),
            "o titulo afirmado tem que ser SO o novo — o heartbeat afirma o \
             conjunto inteiro, entao acumular mostraria o jogo velho"
        );
    }

    /// Parar deixa a vigia sem nada no ar, e parar duas vezes não faz nada.
    ///
    /// O QUE ESTE TESTE PEGA: o "parar" que não para — a presença continuaria
    /// de pé com o jogo fechado, e o laço continuaria acordando a máquina com o
    /// menu parado, que é a coisa que este programa não faz.
    #[test]
    fn parar_desliga_e_e_idempotente() {
        let abortos = Arc::new(AtomicUsize::new(0));
        let mut vigia = Vigia::new();

        vigia.parar();
        assert_eq!(
            abortos.load(Ordering::Acquire),
            0,
            "parar sem jogo aberto nao pode fazer nada"
        );

        vigia.comecar(333, TarefaFalsa(abortos.clone()));
        vigia.parar();
        assert_eq!(abortos.load(Ordering::Acquire), 1);
        assert_eq!(vigia.batendo(), None, "depois de parar nao ha o que afirmar");

        vigia.parar();
        assert_eq!(
            abortos.load(Ordering::Acquire),
            1,
            "parar de novo nao pode abortar uma tarefa que ja saiu"
        );
    }

    /// Largar a vigia aborta o que ela sustentava.
    ///
    /// O QUE ESTE TESTE PEGA: a thread do Xbox encerrando — por erro ou por
    /// fechamento — e deixando um laço batendo atrás dela, sem ninguém para
    /// pará-lo.
    #[test]
    fn largar_a_vigia_aborta() {
        let abortos = Arc::new(AtomicUsize::new(0));
        {
            let mut vigia = Vigia::new();
            vigia.comecar(444, TarefaFalsa(abortos.clone()));
        }
        assert_eq!(abortos.load(Ordering::Acquire), 1);
    }
}
