use super::*;
use std::collections::HashMap;

fn item(chave: &str, tipo: Tipo, porcento: u8) -> Item {
    Item { chave: chave.into(), casa: String::new(), nome: "Mouse X".into(), tipo, porcento, carregando: false, aproximado: false, dormindo: false }
}

fn rodada(itens: Vec<Item>, receptores: &[&str]) -> Rodada {
    Rodada { itens, receptores: receptores.iter().map(|r| r.to_string()).collect() }
}

/* ---- os quadros ---- */

#[test]
fn quadro_do_fa60() {
    assert_eq!(quadro_fa60(&[0x03, 0x55, 0x40, 0x01, 0x52]), Some(carga(82, false)));
    assert_eq!(quadro_fa60(&[0x03, 0xE5, 0x40, 0x03, 0x0A]), Some(carga(10, true)));
    assert_eq!(quadro_fa60(&[0x03, 0x24, 0x41, 0x02, 0x64]), Some(carga(100, true)), "cheia, ainda no cabo");
    assert_eq!(quadro_fa60(&[0x03, 0xE5, 0x01, 0x00, 0x00]), None, "rádio falhando não é 0%");
    assert_eq!(quadro_fa60(&[0x03, 0x55, 0x40, 0x01, 0xFF]), None);
    assert_eq!(quadro_fa60(&[0x03, 0x55, 0x40]), None);
    assert_eq!(quadro_fa60(&[]), None);
}

#[test]
fn relatorios_da_sony() {
    let mut usb = vec![0x80u8; 64];
    usb[0] = 0x01;
    usb[53] = 0x07;
    assert_eq!(relatorio_dualsense(&usb), Some(carga(75, false)));
    usb[53] = 0x1A;
    assert_eq!(relatorio_dualsense(&usb), Some(carga(100, true)));
    usb[53] = 0x25;
    assert_eq!(relatorio_dualsense(&usb), Some(carga(100, true)), "cheia no cabo");
    usb[53] = 0xB0;
    assert_eq!(relatorio_dualsense(&usb), None, "erro de temperatura não é carga");
    let mut bt = vec![0u8; 78];
    bt[0] = 0x31;
    bt[54] = 0x03;
    assert_eq!(relatorio_dualsense(&bt), Some(carga(35, false)));
    assert_eq!(relatorio_dualsense(&[0x01, 0x80, 0x80, 0, 0, 8, 0, 0, 0, 0]), None, "Bluetooth simples não traz a carga");

    usb[30] = 0x05;
    assert_eq!(relatorio_dualshock4(&usb), Some(carga(55, false)));
    usb[30] = 0x1B;
    assert_eq!(relatorio_dualshock4(&usb), Some(carga(100, true)));
    usb[30] = 0x1E;
    assert_eq!(relatorio_dualshock4(&usb), None);
    let mut vazio = vec![0u8; 64];
    vazio[0] = 0x01;
    assert_eq!(relatorio_dualshock4(&vazio), None, "adaptador sem controle");
    let mut bt = vec![0u8; 78];
    bt[0] = 0x11;
    bt[32] = 0x18;
    assert_eq!(relatorio_dualshock4(&bt), Some(carga(85, true)));
}

#[test]
fn recursos_da_logitech() {
    assert_eq!(recurso_de_bateria(0x1004, &[73, 4, 0, 0]), Some(carga(73, false)));
    assert_eq!(recurso_de_bateria(0x1004, &[73, 4, 1, 1]), Some(carga(73, true)));
    assert_eq!(recurso_de_bateria(0x1004, &[0, 2, 0, 0]), Some(Carga { porcento: 15, carregando: false, aproximado: true }));
    assert_eq!(recurso_de_bateria(0x1004, &[0, 0, 0, 0]), None);
    assert_eq!(recurso_de_bateria(0x1000, &[50, 20, 0]), Some(carga(50, false)));
    assert_eq!(recurso_de_bateria(0x1000, &[0, 0, 1]), None, "carregando sem dizer quanto");
    assert_eq!(recurso_de_bateria(0x1000, &[0, 0, 3]), Some(carga(100, true)));
    let v = recurso_de_bateria(0x1001, &[0x0F, 0x0A, 0x80]).unwrap(); // 3850 mV
    assert!((v.porcento, v.carregando, v.aproximado) == (55, true, true), "{v:?}");
    assert_eq!(recurso_de_bateria(0x1001, &[0, 0, 0]), None);
    assert_eq!(recurso_de_bateria(0x1004, &[1]), None);
    assert_eq!(registro_de_bateria(0x0D, &[64, 0, 0x40]), Some(carga(64, true)));
    assert_eq!(registro_de_bateria(0x07, &[3, 0, 0]), Some(Carga { porcento: 15, carregando: false, aproximado: true }));
    assert_eq!(registro_de_bateria(0x07, &[0, 0, 0]), None);
}

#[test]
fn a_tensao_so_sobe() {
    let mut antes = 0;
    for mv in 3000..4400 {
        let p = porcento_da_tensao(mv);
        assert!(p >= antes && p <= 100);
        antes = p;
    }
    assert_eq!((porcento_da_tensao(3000), antes), (0, 100));
}

#[test]
fn xinput_so_conta_o_que_e_sem_fio() {
    assert_eq!(carga_xinput(1, 3), None, "com fio");
    assert_eq!(carga_xinput(0, 0), None);
    assert_eq!(carga_xinput(2, 1).unwrap().porcento, 20);
    assert!(carga_xinput(3, 3).unwrap().aproximado);
}

/// Nenhum relatório quebrado derruba a leitura.
#[test]
fn bytes_quaisquer_nao_derrubam() {
    let mut s = 0x9E37_79B9u32;
    for _ in 0..50_000 {
        let mut proximo = || {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            s
        };
        let n = proximo() as usize % 80;
        let mut r: Vec<u8> = (0..n).map(|_| proximo() as u8).collect();
        if n > 0 && proximo() % 2 == 0 {
            r[0] = [0x01, 0x03, 0x10, 0x11, 0x31][proximo() as usize % 5];
        }
        let cargas = [quadro_fa60(&r), relatorio_dualsense(&r), relatorio_dualshock4(&r), recurso_de_bateria(0x1000, &r), recurso_de_bateria(0x1001, &r), recurso_de_bateria(0x1004, &r), registro_de_bateria(7, &r), registro_de_bateria(13, &r)];
        assert!(cargas.iter().flatten().all(|c| c.porcento <= 100));
        let _ = resposta_hidpp(&r, 1, 0, MARCA);
    }
}

/* ---- a conversa com a Logitech ---- */

#[test]
fn separa_a_nossa_resposta_da_dos_outros() {
    let r = |b: [u8; 7]| resposta_hidpp(&b, 2, 6, 0x1B);
    assert_eq!(r([0x10, 2, 6, 0x1B, 80, 4, 0]), Some(Resposta::Ok(vec![80, 4, 0])));
    assert_eq!(r([0x10, 2, 6, 0x1A, 80, 4, 0]), None, "pedido do G HUB");
    assert_eq!(r([0x10, 1, 6, 0x1B, 80, 4, 0]), None, "outro aparelho");
    assert_eq!(r([0x10, 2, 0x8F, 6, 0x1B, 9, 0]), Some(Resposta::Erro1(9)));
    assert_eq!(r([0x11, 2, 0xFF, 6, 0x1B, 7, 0]), Some(Resposta::Erro2(7)));
    assert_eq!(r([0x20, 2, 6, 0x1B, 80, 4, 0]), None);
}

/// Um receptor de mentira: o mouse na vaga 2, que pode dormir, e o resto vazio.
struct Falso {
    dorme: bool,
    porcento: u8,
    pedidos: usize,
}

impl Conversa for Falso {
    fn pedir(&mut self, alvo: u8, sub: u8, endereco: u8, p: [u8; 3]) -> Resposta {
        self.pedidos += 1;
        match alvo {
            DIRETO => return Resposta::Erro1(1),
            2 if self.dorme => return Resposta::Erro1(9),
            2 => {}
            _ => return Resposta::Erro1(8),
        }
        assert_eq!(endereco & 0x0F, MARCA);
        let cheio = |b: &[u8]| {
            let mut v = b.to_vec();
            v.resize(16, 0);
            Resposta::Ok(v)
        };
        match (sub, endereco >> 4, p) {
            (0, 0, [0x10, 0x04, _]) => cheio(&[6]),
            (0, 0, [0x00, 0x05, _]) => cheio(&[3]),
            (0, 0, _) => cheio(&[0]),
            (3, 0, _) => cheio(&[24]),
            (3, 1, [de, ..]) => cheio(&b"MX Master 3S For Business"[de as usize..(de as usize + 16).min(24)]),
            (3, 2, _) => cheio(&[3]),
            (6, 1, _) => cheio(&[self.porcento, 8, 0, 0]),
            _ => Resposta::Erro2(7),
        }
    }
}

#[test]
fn acha_o_mouse_no_receptor_e_guarda_o_caminho() {
    let mut c = Falso { dorme: false, porcento: 90, pedidos: 0 };
    let mut l = Logitech::default();
    let r = l.rodada(&mut c, "rec", "vid_046d&pid_c548");
    assert_eq!(r.len(), 1);
    assert_eq!((r[0].chave.as_str(), r[0].nome.as_str(), r[0].tipo, r[0].porcento), ("rec|2", "MX Master 3S For Busines", Tipo::Mouse, 90));
    let primeira = c.pedidos;
    c.porcento = 89;
    c.pedidos = 0;
    assert_eq!(l.rodada(&mut c, "rec", "")[0].porcento, 89);
    assert!(c.pedidos < primeira, "a segunda vez já sabe onde perguntar: {} e {primeira}", c.pedidos);
    c.dorme = true;
    assert!(l.rodada(&mut c, "rec", "").is_empty());
    assert_eq!(l.vagas.len(), 1, "dormir não faz esquecer o aparelho");
}

/// Aparelho por cabo que não tem bateria: conhecido, sem carga e sem perguntar de novo.
#[test]
fn aparelho_com_fio_nao_inventa_carga() {
    struct ComFio(usize);
    impl Conversa for ComFio {
        fn pedir(&mut self, alvo: u8, _: u8, _: u8, _: [u8; 3]) -> Resposta {
            assert_eq!(alvo, DIRETO, "não procura vagas num mouse com fio");
            self.0 += 1;
            Resposta::Ok(vec![0; 16])
        }
    }
    let (mut c, mut l) = (ComFio(0), Logitech::default());
    assert!(l.rodada(&mut c, "rec", "").is_empty());
    let n = c.0;
    assert!(l.rodada(&mut c, "rec", "").is_empty());
    assert_eq!(c.0, n);
}

/* ---- os caminhos ---- */

#[test]
fn caminhos_do_usb_e_do_bluetooth() {
    let curto = r"\\?\hid#vid_046d&pid_c548&mi_02&col01#7&1a2b&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    let longo = r"\\?\hid#vid_046d&pid_c548&mi_02&col02#7&1a2b&0&0001#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    assert_eq!(vid_pid(curto), Some((0x046D, 0xC548)));
    assert_eq!(grupo(curto), grupo(longo));
    assert_eq!(grupo(curto), "vid_046d&pid_c548&mi_02#7&1a2b&0");
    let bt = r"\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&0002054c_pid&0ce6#8&99&0&0000#{4d1e55b2}";
    assert_eq!(vid_pid(bt), Some((0x054C, 0x0CE6)));
    assert_eq!(vid_pid(r"\\?\hid#vid_é"), None);
    assert_eq!(vid_pid(""), None);
}

#[test]
fn endereco_bluetooth() {
    assert_eq!(endereco_bt(r"bthenum\dev_a1b2c3d4e5f6\7&1&0&bluetoothdevice_a1b2c3d4e5f6").as_deref(), Some("a1b2c3d4e5f6"));
    assert_eq!(endereco_bt(r"bthenum\{0000111e-0000-1000-8000-00805f9b34fb}_vid&0001004c_pid&200e\7&1&0&a1b2c3d4e5f6_c00000000").as_deref(), Some("a1b2c3d4e5f6"));
    assert_eq!(endereco_bt(r"bthle\{0000180f-0000-1000-8000-00805f9b34fb}\7&1&0"), None, "o fim do GUID não é endereço");
    assert_eq!(endereco_bt("a1b2c3d4e5f60"), None);
}

#[test]
fn so_vale_o_bluetooth_conectado() {
    let no = |nome: &str, conectado, bateria, classe| NoBt { nome: nome.into(), conectado, bateria, classe, voz: false };
    let nos = HashMap::from([
        ("aaaaaaaaaaaa".to_string(), no("WH-1000XM5", true, Some(70), 0x240404)),
        ("bbbbbbbbbbbb".to_string(), no("Fone velho", false, Some(10), 0x240404)),
        ("cccccccccccc".to_string(), no("Celular", true, None, 0x5A020C)),
        ("dddddddddddd".to_string(), no("MX Anywhere", true, Some(44), 0)),
        ("eeeeeeeeeeee".to_string(), no("Xbox Wireless Controller", true, Some(66), 0)),
    ]);
    let itens = itens_bluetooth(nos, |e| (e == "dddddddddddd").then_some(Tipo::Mouse));
    let v: Vec<_> = itens.iter().map(|i| (i.nome.as_str(), i.tipo, i.porcento)).collect();
    assert_eq!(v, [("WH-1000XM5", Tipo::Fone, 70), ("MX Anywhere", Tipo::Mouse, 44), ("Xbox Wireless Controller", Tipo::Controle, 66)]);
}

/* ---- a memória e os avisos ---- */

#[test]
fn quem_dorme_guarda_a_carga_e_some_depois() {
    let t = Instant::now();
    let mut m = Memoria::default();
    let (i, _) = m.juntar(rodada(vec![item("rec|1", Tipo::Mouse, 60), item("bt:aa", Tipo::Fone, 50)], &["rec"]), t);
    assert_eq!(i.len(), 2);
    let (i, _) = m.juntar(rodada(vec![], &["rec"]), t + Duration::from_secs(60));
    assert_eq!(i.len(), 1, "o fone desconectou: some na hora");
    assert!(i[0].dormindo && i[0].porcento == 60);
    let (i, _) = m.juntar(rodada(vec![item("rec|1", Tipo::Mouse, 59)], &["rec"]), t + Duration::from_secs(90));
    assert!(!i[0].dormindo);
    let (i, _) = m.juntar(rodada(vec![], &["rec"]), t + Duration::from_secs(90) + VALIDADE);
    assert!(i.is_empty());
    m.juntar(rodada(vec![item("rec|1", Tipo::Mouse, 59)], &["rec"]), t);
    assert!(m.juntar(rodada(vec![], &[]), t).0.is_empty(), "receptor tirado da porta");
}

#[test]
fn avisa_uma_vez_em_cada_limite() {
    let t = Instant::now();
    let mut m = Memoria::default();
    let mut avisos = Vec::new();
    for p in [22, 21, 20, 19, 18, 12, 10, 9, 21, 20, 6, 5, 4, 3, 0] {
        for a in m.juntar(rodada(vec![item("rec|1", Tipo::Mouse, p)], &["rec"]), t).1 {
            avisos.push((p, a.titulo));
        }
    }
    let v: Vec<_> = avisos.iter().map(|(p, t)| (*p, t.as_str())).collect();
    assert_eq!(v, [(19, "Bateria fraca"), (10, "Bateria fraca"), (6, "Bateria fraca"), (5, "Bateria quase no fim")]);
}

#[test]
fn uma_leitura_solta_nao_avisa_e_carregar_rearma() {
    let t = Instant::now();
    let mut m = Memoria::default();
    let mut passo = |p, carregando| m.juntar(rodada(vec![Item { carregando, ..item("rec|1", Tipo::Mouse, p) }], &["rec"]), t).1.len();
    assert_eq!([passo(80, false), passo(3, false), passo(80, false)], [0, 0, 0]);
    assert_eq!([passo(15, false), passo(15, false), passo(15, false)], [0, 1, 0]);
    assert_eq!([passo(15, true), passo(16, true)], [0, 0], "no carregador não avisa");
    assert_eq!([passo(16, false), passo(16, false)], [0, 1], "saiu do carregador ainda fraco");
}

/* ---- a tela ---- */

#[test]
fn cada_carga_na_sua_linha() {
    let ap = |id: &str, tipo| Aparelho { id: id.into(), nome: "x".into(), tipo };
    let itens = de_exemplo();
    let todos = [
        ap("gi:1", aparelhos::Tipo::Controle),
        ap("ri:hid#vid_1d57&pid_fa60&mi_00#7&1", aparelhos::Tipo::Mouse),
        ap("ri:hid#vid_1d57&pid_fa60&mi_01#7&1", aparelhos::Tipo::Teclado),
        ap("ri:hid#vid_046d&pid_c548&mi_00#7&1", aparelhos::Tipo::Teclado),
    ];
    let achou: Vec<_> = todos.iter().map(|a| do_aparelho(a, &todos, &itens).map(|i| i.chave.as_str())).collect();
    assert_eq!(achou, [Some("ex:1"), Some("ex:2"), None, Some("ex:3")], "o teclado de mentira do receptor do mouse fica sem carga");
    let resto: Vec<_> = sem_linha(&todos, &itens).map(|i| i.chave.as_str()).collect();
    assert_eq!(resto, ["ex:4"]);
    // Dois controles: não dá para saber de qual é a carga.
    let dois = [ap("gi:1", aparelhos::Tipo::Controle), ap("gi:2", aparelhos::Tipo::Controle)];
    assert_eq!(do_aparelho(&dois[0], &dois, &itens), None);
    assert_eq!(controle(&itens).unwrap().chave, "ex:1");
}

#[test]
fn as_frases() {
    let mut i = item("a", Tipo::Mouse, 82);
    assert_eq!(i.frase(), "82% de bateria");
    i.carregando = true;
    assert_eq!(i.frase(), "82%, carregando");
    i.dormindo = true;
    assert_eq!(i.frase(), "82% na última leitura (dormindo)");
    i.aproximado = true;
    assert_eq!(i.texto(), "~82%");
    assert_eq!(i.titulo(), "Mouse X");
    i.nome = "MX Master 3S".into();
    assert_eq!(i.titulo(), "Mouse · MX Master 3S");
}

/// `cargo test baterias_de_verdade -- --ignored --nocapture`: os aparelhos deste PC. Com
/// `ESPERAR=minutos`, espera alguém mexer no PC primeiro: parado, o mouse dorme e não responde.
#[test]
#[ignore]
fn baterias_de_verdade() {
    let mut f = Fontes::default();
    let minutos: u64 = std::env::var("ESPERAR").ok().and_then(|m| m.parse().ok()).unwrap_or(0);
    let ate = Instant::now() + Duration::from_secs(minutos * 60);
    while Instant::now() < ate && unsafe { parado_ha() } > Duration::from_secs(3) {
        std::thread::sleep(Duration::from_secs(1));
    }
    println!("parado há {:?}", unsafe { parado_ha() });
    // O que cada vaga do receptor Logitech responde a um pedido qualquer.
    let caminhos: Vec<String> = unsafe { caminhos_hid() }.into_iter().filter(|c| c.contains("vid_046d&") && c.contains("&mi_02")).collect();
    if let Some(mut c) = unsafe { Canal::abrir(&caminhos.iter().collect::<Vec<_>>()) } {
        for alvo in (1..=6).chain([DIRETO]) {
            println!("  vaga {alvo:02x}: {:?}", c.funcao(alvo, 0, 0, [0x10, 0x04, 0]));
        }
    }
    // Uma rodada, e mais enquanto ninguém acordar (até o prazo).
    loop {
        let t = Instant::now();
        let r = unsafe { f.perguntar() };
        if !r.itens.is_empty() || Instant::now() >= ate {
            println!("{:?} receptores {:?}", t.elapsed(), r.receptores);
            for i in &r.itens {
                println!("  {:<9} {:<30} {} [{}]", i.tipo.nome(), i.nome, i.frase(), i.chave);
            }
            break;
        }
        std::thread::sleep(Duration::from_secs(5));
    }
    for (g, l) in &f.logitech {
        println!("{g}: {:?}", l.vagas);
    }
}

/// `cargo test escuta_de_verdade -- --ignored --nocapture`: tudo o que o receptor do mouse e os
/// canais da Logitech mandam sozinhos em `ESPERAR` minutos (só escuta).
#[test]
#[ignore]
fn escuta_de_verdade() {
    let minutos: u64 = std::env::var("ESPERAR").ok().and_then(|m| m.parse().ok()).unwrap_or(1);
    unsafe {
        let mut portas: Vec<(String, Porta)> = caminhos_hid()
            .into_iter()
            .filter(|c| c.contains("vid_1d57") || (c.contains("vid_046d") && c.contains("&mi_02")))
            .filter_map(|c| Porta::abrir(&c, false).map(|p| (grupo(&c), p)))
            .collect();
        for (g, p) in &portas {
            println!("{g} {:04x}:{:04x} {} bytes", p.pagina, p.uso, p.entrada.len());
        }
        let t = Instant::now();
        let mut iguais: HashMap<String, u32> = HashMap::new();
        while t.elapsed() < Duration::from_secs(minutos * 60) {
            for (_, p) in &mut portas {
                p.comecar();
            }
            for (g, p) in &mut portas {
                if WaitForSingleObject(p.evento, 20) == WAIT_OBJECT_0 && p.lendo {
                    let Some(r) = p.colher() else { continue };
                    let quadro = format!("{g} {:02x?}", r);
                    let n = iguais.entry(quadro.clone()).or_default();
                    *n += 1;
                    if *n <= 2 {
                        println!("{:7.1}s parado {:?} {quadro}", t.elapsed().as_secs_f32(), parado_ha());
                    }
                }
            }
        }
        println!("parado há {:?}; {:?}", parado_ha(), iguais);
    }
}
