//! O servidor da página do celular: a parte que o Matrix e o serviço dele têm em comum.
//!
//! QUEM RODA ISTO: o `matrix_celular.exe`, que abre com o Windows e fica no ar com o Matrix
//! fechado (ver `bin/matrix_celular.rs`), e o próprio Matrix, por dentro do PC, para o serviço
//! perguntar pela biblioteca e pela fila (ver `celular.rs`). Sem o serviço, o Matrix atende o
//! celular sozinho, com esta mesma página.
//!
//! SÓ NA REDE DE CASA E SÓ COM A CHAVE: o servidor recusa endereço que não seja da rede local
//! (10/8, 172.16/12, 192.168/16, 169.254/16, o próprio PC e os equivalentes IPv6), e toda
//! chamada precisa da chave guardada em `%LOCALAPPDATA%\Vitrine\celular.txt`. O endereço com a
//! chave (`http://<ip>:8370/?t=<chave>`) entra uma vez; a página guarda a chave num cookie e
//! tira ela da barra de endereço. Na tela aparece um código de 6 dígitos que vale por ela.
//!
//! HTTP NA MÃO, uma linha de execução por conexão: são um ou dois celulares, pedidos pequenos,
//! e nada justifica um servidor inteiro como dependência.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub const PORTA: u16 = 8370;
/// Onde o Matrix aberto diz em que porta de dentro do PC ele responde ao serviço.
pub const PORTA_DO_MATRIX: &str = "celular-porta.txt";
/// A janela (invisível) do serviço: o Matrix o acha e o fecha por ela. O título diz que
/// versão e que programa é (ver `titulo_do_servico`).
pub const CLASSE_DO_SERVICO: &str = "Matrix.Celular";
pub fn titulo_do_servico(exe: &std::path::Path) -> String { format!("{} {}", env!("CARGO_PKG_VERSION"), exe.display()).to_lowercase() }
const PAGINA: &str = include_str!("celular.html");
/// Conexões ao mesmo tempo: a página usa meia dúzia. O serviço fica no ar o dia todo, e quem
/// abrisse milhares sem mandar nada gastaria a memória do PC.
const MAX_CONEXOES: usize = 48;

/// O que uma rota devolve.
pub struct Resposta { pub status: String, pub tipo: String, /// Para onde ir (302).
    pub local: String, pub corpo: Vec<u8> }

impl Resposta {
    /// Uma resposta em JSON; com `erro` dentro, sai como recusa.
    pub fn json(v: serde_json::Value) -> Self {
        Self::com(if v.get("erro").is_some() { "422 Unprocessable Entity" } else { "200 OK" }, v)
    }
    pub fn com(status: &str, v: serde_json::Value) -> Self {
        Self { status: status.into(), tipo: "application/json; charset=utf-8".into(), local: String::new(), corpo: v.to_string().into_bytes() }
    }
    pub fn erro(status: &str, texto: &str) -> Self { Self::com(status, serde_json::json!({ "erro": texto })) }
    pub fn nao_achei() -> Self { Self { status: "404 Not Found".into(), tipo: "text/plain".into(), local: String::new(), corpo: b"nao achei".to_vec() } }
    pub fn ir_para(url: &str) -> Self { Self { status: "302 Found".into(), tipo: "text/plain".into(), local: url.into(), corpo: Vec::new() } }
    pub fn ok(&self) -> bool { self.status.starts_with("200") }
    pub fn valor(&self) -> serde_json::Value { serde_json::from_slice(&self.corpo).unwrap_or_default() }
}

/// Quem responde o que só o Matrix aberto sabe (a biblioteca, a fila, o jogo).
pub type Matrix = Box<dyn Fn(&Requisicao) -> Resposta + Send + Sync>;

pub struct Casa {
    pub chave: String,
    pub matrix: Matrix,
    /// Falso na porta de dentro do PC: só o que é do Matrix, sem página nem código.
    pub publica: bool,
}

/// Atende até `parar`. O `accept` fica parado esperando: quem manda parar abre uma conexão
/// para o laço acordar (ver `acordar`).
pub fn servir(ouvinte: TcpListener, parar: Arc<AtomicBool>, casa: Arc<Casa>) {
    static ABERTAS: AtomicUsize = AtomicUsize::new(0);
    struct Vaga;
    impl Drop for Vaga { fn drop(&mut self) { ABERTAS.fetch_sub(1, Ordering::AcqRel); } }
    for conexao in ouvinte.incoming().flatten() {
        if parar.load(Ordering::SeqCst) { break; }
        ABERTAS.fetch_add(1, Ordering::AcqRel);
        let vaga = Vaga;
        if ABERTAS.load(Ordering::Acquire) > MAX_CONEXOES { continue; }
        let casa = casa.clone();
        let _ = std::thread::Builder::new().name("matrix-celular-conexao".into())
            .spawn(move || { let _vaga = vaga; let _ = atender(conexao, &casa); });
    }
}

/// Acorda o laço de `servir` depois da ordem de parar.
pub fn acordar(porta: u16) {
    let _ = TcpStream::connect_timeout(&(std::net::Ipv4Addr::LOCALHOST, porta).into(), Duration::from_millis(500));
}

/// O endereço para o celular, sem a chave (`http://192.168.1.20:8370`).
pub fn endereco(porta: u16) -> String {
    format!("http://{}:{porta}", ip_local().map_or("localhost".into(), |ip| ip.to_string()))
}

/// Deixa o endereço com a chave e o código em `celular-endereco.txt`, para quem perdeu os dois.
pub fn anotar_endereco(chave: &str) {
    let texto = format!("{}/?t={chave}\r\ncódigo: {}\r\n", endereco(PORTA), codigo(chave));
    let _ = std::fs::write(raiz_vitrine().join("celular-endereco.txt"), texto);
}

/// A regra do firewall para o celular, quando falta.
///
/// O INSTALADOR CRIA A REGRA, MAS A ATUALIZAÇÃO PELO MENU NÃO RODA O INSTALADOR: quem veio
/// de uma versão anterior pelo Dashboard ficaria com o celular barrado pelo Windows. O
/// Tungsten abre como administrador (`elevacao.rs`), então ele mesmo cria a regra: porta
/// 8370, só a sub-rede local, o mesmo nome do instalador (que a apaga ao desinstalar).
pub fn liberar_no_firewall() {
    use std::os::windows::process::CommandExt;
    const NOME: &str = "name=Tungsten (celular)";
    let netsh = |args: &[&str]| std::process::Command::new("netsh").args(args)
        .creation_flags(0x0800_0000).stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
    if netsh(&["advfirewall", "firewall", "show", "rule", NOME]).is_ok_and(|s| s.success()) { return; }
    let porta = format!("localport={PORTA}");
    match netsh(&["advfirewall", "firewall", "add", "rule", NOME, "dir=in", "action=allow", "protocol=TCP", &porta, "remoteip=localsubnet", "profile=any"]) {
        Ok(s) if s.success() => eprintln!("celular: regra do firewall criada"),
        _ => eprintln!("celular: sem permissão para criar a regra do firewall"),
    }
}

/// O código de 6 dígitos que vale pela chave: sai dela, então é o mesmo a cada abertura.
pub fn codigo(chave: &str) -> String {
    let n = u64::from_str_radix(chave.get(..15).unwrap_or("0"), 16).unwrap_or(0);
    format!("{:06}", n % 1_000_000)
}

/* CHUTAR O CÓDIGO NÃO DÁ: são um milhão de códigos, e depois de 5 erros seguidos o
 * servidor recusa qualquer código por um minuto (para todos: quem chuta troca de
 * endereço fácil). Um acerto zera a conta. */
static ERROS: std::sync::Mutex<(u32, Option<std::time::Instant>)> = std::sync::Mutex::new((0, None));

/// Confere o código digitado. `Err` com os segundos que faltam quando está travado.
fn conferir_codigo(digitado: &str, certo: &str) -> Result<bool, u64> {
    let mut e = ERROS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(ate) = e.1 {
        let agora = std::time::Instant::now();
        if agora < ate { return Err((ate - agora).as_secs() + 1); }
        *e = (0, None);
    }
    let digitado: String = digitado.chars().filter(char::is_ascii_digit).collect();
    if mesma_chave(&digitado, certo) {
        *e = (0, None);
        return Ok(true);
    }
    e.0 += 1;
    if e.0 >= 5 { e.1 = Some(std::time::Instant::now() + Duration::from_secs(60)); }
    Ok(false)
}

/// A chave guardada, ou uma nova (32 dígitos hexadecimais) na primeira vez.
pub fn chave() -> String {
    let raiz = raiz_vitrine();
    let arquivo = raiz.join("celular.txt");
    let guardada = || std::fs::read_to_string(&arquivo).ok().map(|t| t.trim().to_string())
        .filter(|t| t.len() >= 16 && t.chars().all(|c| c.is_ascii_hexdigit()));
    if let Some(t) = guardada() { return t; }
    use std::hash::{BuildHasher, Hasher};
    let mut nova = String::new();
    for _ in 0..2 {
        // `RandomState` sai das chaves aleatórias do sistema a cada criação.
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
        h.write_u32(std::process::id());
        nova.push_str(&format!("{:016x}", h.finish()));
    }
    let _ = std::fs::create_dir_all(&raiz);
    /* NA PRIMEIRA VEZ, O MATRIX E O SERVIÇO CRIAM JUNTOS: vale a de quem pôs o arquivo no lugar
     * primeiro, e o outro lê a dele. Com cada um na sua, o celular entrava num e o outro
     * recusava. O `rename` do Windows troca o que existe; o `hard_link` não. */
    let temp = raiz.join(format!("celular-{}-{:?}.tmp", std::process::id(), std::thread::current().id()));
    let posta = std::fs::write(&temp, &nova).and_then(|_| std::fs::hard_link(&temp, &arquivo));
    let _ = std::fs::remove_file(&temp);
    if posta.is_ok() { return nova; }
    if let Some(t) = guardada() { return t; }
    // Arquivo estragado, ou um disco sem `hard_link`.
    let _ = std::fs::write(&arquivo, &nova);
    nova
}

/// O endereço deste PC na rede de casa: o da placa Ethernet ou Wi-Fi com gateway.
///
/// NÃO É A ROTA DE SAÍDA: com uma VPN ligada (ProtonVPN, neste PC), a rota padrão é o túnel
/// e o endereço dele (`10.2.0.2`) não existe para o celular no Wi-Fi. Túnel e placa virtual
/// (VMware, Hyper-V, VirtualBox) ficam de fora; sem placa assim, cai na rota de saída.
pub fn ip_local() -> Option<IpAddr> {
    if let Some(ip) = unsafe { ip_da_placa() } { return Some(IpAddr::V4(ip)); }
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    s.local_addr().ok().map(|a| a.ip()).filter(|ip| !ip.is_unspecified())
}

unsafe fn ip_da_placa() -> Option<std::net::Ipv4Addr> {
    use windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_SUCCESS};
    use windows::Win32::NetworkManagement::IpHelper::*;
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
    const ETHERNET: u32 = 6;
    const WIFI: u32 = 71;
    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_DNS_SERVER | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_ANYCAST;
    let mut tamanho = 32 * 1024u32;
    let mut buf: Vec<u64> = Vec::new();
    for _ in 0..4 {
        buf = vec![0u64; (tamanho as usize).div_ceil(8)];
        let r = GetAdaptersAddresses(AF_INET.0 as u32, flags, None, Some(buf.as_mut_ptr().cast()), &mut tamanho);
        if r == ERROR_SUCCESS.0 { break; }
        if r != ERROR_BUFFER_OVERFLOW.0 { return None; }
    }
    let mut melhor: Option<(u8, std::net::Ipv4Addr)> = None;
    let mut placa = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    while !placa.is_null() {
        let a = &*placa;
        placa = a.Next;
        let descricao = a.Description.to_string().unwrap_or_default().to_lowercase();
        let virtual_ = ["vmware", "virtualbox", "hyper-v", "virtual", "wireguard", "tap-", "tunnel", "vpn"].iter().any(|m| descricao.contains(m));
        if a.OperStatus != IfOperStatusUp || !(a.IfType == ETHERNET || a.IfType == WIFI) || a.FirstGatewayAddress.is_null() || virtual_ {
            continue;
        }
        let mut u = a.FirstUnicastAddress;
        while !u.is_null() {
            let end = &*u;
            u = end.Next;
            let sa = end.Address.lpSockaddr;
            if sa.is_null() || (*sa).sa_family != AF_INET { continue; }
            let v4 = &*(sa as *const SOCKADDR_IN);
            let ip = std::net::Ipv4Addr::from(u32::from_be(v4.sin_addr.S_un.S_addr));
            if !ip.is_private() { continue; }
            // Cabo antes de Wi-Fi: com os dois, o cabo é o que está na mesma rede da TV.
            let nota = if a.IfType == ETHERNET { 2 } else { 1 };
            if melhor.is_none_or(|(n, _)| nota > n) { melhor = Some((nota, ip)); }
        }
    }
    melhor.map(|(_, ip)| ip)
}

/// Só a rede local e o próprio PC.
pub fn da_rede_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() { return da_rede_local(IpAddr::V4(v4)); }
            let s = v6.segments()[0];
            v6.is_loopback() || (s & 0xfe00) == 0xfc00 || (s & 0xffc0) == 0xfe80
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Requisicao {
    pub metodo: String,
    pub caminho: String,
    /// O endereço como veio (caminho e consulta), para repassar ao Matrix.
    pub alvo: String,
    pub consulta: Vec<(String, String)>,
    cookie_chave: Option<String>,
    pub corpo: Vec<u8>,
}

impl Requisicao {
    /// Um pedido feito aqui dentro, sem celular.
    pub fn nova(metodo: &str, alvo: &str, corpo: serde_json::Value) -> Self {
        let (caminho, consulta) = alvo.split_once('?').unwrap_or((alvo, ""));
        Self { metodo: metodo.into(), caminho: caminho.into(), alvo: alvo.into(), consulta: decodificar_consulta(consulta), cookie_chave: None,
            corpo: if corpo.is_null() { Vec::new() } else { corpo.to_string().into_bytes() } }
    }
    pub fn param(&self, nome: &str) -> String { self.consulta.iter().find(|(k, _)| k == nome).map(|(_, v)| v.clone()).unwrap_or_default() }
    pub fn json(&self) -> serde_json::Value { serde_json::from_slice(&self.corpo).unwrap_or_default() }
    pub fn e(&self, metodo: &str, caminho: &str) -> bool { self.metodo == metodo && self.caminho == caminho }
}

fn ler(conexao: &TcpStream) -> Option<Requisicao> {
    let mut leitor = BufReader::new(conexao.try_clone().ok()?);
    let mut primeira = String::new();
    leitor.read_line(&mut primeira).ok()?;
    let mut partes = primeira.split_whitespace();
    let metodo = partes.next()?.to_string();
    let alvo = partes.next()?.to_string();
    let (mut tamanho, mut cookie_chave) = (0usize, None);
    let mut lidos = primeira.len();
    loop {
        let mut linha = String::new();
        if leitor.read_line(&mut linha).ok()? == 0 { break; }
        lidos += linha.len();
        if lidos > 16 * 1024 { return None; }
        let linha = linha.trim_end();
        if linha.is_empty() { break; }
        let Some((nome, valor)) = linha.split_once(':') else { continue };
        let (nome, valor) = (nome.trim().to_ascii_lowercase(), valor.trim());
        if nome == "content-length" { tamanho = valor.parse().unwrap_or(0); }
        if nome == "cookie" {
            cookie_chave = valor.split(';').filter_map(|c| c.trim().strip_prefix("t=")).next().map(str::to_string);
        }
    }
    if tamanho > 64 * 1024 { return None; }
    let mut corpo = vec![0; tamanho];
    leitor.read_exact(&mut corpo).ok()?;
    let (caminho, consulta) = alvo.split_once('?').unwrap_or((&alvo, ""));
    Some(Requisicao { metodo, caminho: caminho.to_string(), consulta: decodificar_consulta(consulta), cookie_chave, corpo, alvo: alvo.clone() })
}

fn decodificar_consulta(texto: &str) -> Vec<(String, String)> {
    texto.split('&').filter(|p| !p.is_empty()).map(|p| {
        let (k, v) = p.split_once('=').unwrap_or((p, ""));
        (porcento(k), porcento(v))
    }).collect()
}

/// `%C3%A9` e `+` de volta a texto.
fn porcento(texto: &str) -> String {
    let b = texto.as_bytes();
    let mut saida = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => saida.push(b' '),
            b'%' if i + 2 < b.len() => {
                match u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16) {
                    Ok(v) => { saida.push(v); i += 2; }
                    Err(_) => saida.push(b'%'),
                }
            }
            c => saida.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&saida).into_owned()
}

fn responder(mut conexao: &TcpStream, status: &str, tipo: &str, extra: &str, corpo: &[u8]) -> std::io::Result<()> {
    let guarda = if extra.contains("Cache-Control") { "" } else { "Cache-Control: no-store\r\n" };
    write!(conexao, "HTTP/1.1 {status}\r\nContent-Type: {tipo}\r\nContent-Length: {}\r\n{guarda}X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n{extra}\r\n", corpo.len())?;
    conexao.write_all(corpo)?;
    conexao.flush()
}

/// Comparação em tempo constante: a chave não vaza pelo tempo de resposta.
fn mesma_chave(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// A página que pede o código, com o aviso de erro quando houver.
fn pagina_codigo(aviso: &str) -> String {
    include_str!("celular-codigo.html").replace("<!--aviso-->", &if aviso.is_empty() { String::new() } else { format!(r#"<p class="erro" role="alert">{aviso}</p>"#) })
}

/// O que não muda com a versão aberta (as letras): o celular guarda por um ano.
const DE_CASA: [(&str, &str, &[u8]); 6] = [
    ("/letra/titulo.ttf", "font/ttf", include_bytes!("../assets/console/fontes/titulo-forte.ttf")),
    ("/letra/media.ttf", "font/ttf", include_bytes!("../assets/console/fontes/tungsten-sans-medium.ttf")),
    ("/letra/forte.ttf", "font/ttf", include_bytes!("../assets/console/fontes/tungsten-sans-semibold.ttf")),
    ("/icone.svg", "image/svg+xml", ICONE.as_bytes()),
    ("/icone-180.png", "image/png", include_bytes!("../assets/celular/icone-180.png")),
    ("/icone-512.png", "image/png", include_bytes!("../assets/celular/icone-512.png")),
];

fn atender(conexao: TcpStream, casa: &Casa) -> std::io::Result<()> {
    let _ = conexao.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = conexao.set_write_timeout(Some(Duration::from_secs(10)));
    let _ = conexao.set_nodelay(true);
    if !conexao.peer_addr().is_ok_and(|a| if casa.publica { da_rede_local(a.ip()) } else { a.ip().is_loopback() }) {
        return Ok(());
    }
    let Some(req) = ler(&conexao) else { return responder(&conexao, "400 Bad Request", "text/plain", "", b"pedido invalido") };
    let na_consulta = req.consulta.iter().find(|(k, _)| k == "t").map(|(_, v)| v.as_str());
    let autorizado = na_consulta.or(req.cookie_chave.as_deref()).is_some_and(|t| mesma_chave(t, &casa.chave));
    if !casa.publica {
        return devolver(&conexao, &if autorizado { (casa.matrix)(&req) } else { Resposta::erro("401 Unauthorized", "sem chave") });
    }

    if req.metodo == "GET" {
        if req.caminho == "/manifest.webmanifest" {
            let m = serde_json::json!({
                "name": "Matrix", "short_name": "Matrix", "start_url": "/", "display": "standalone",
                "background_color": "#030605", "theme_color": "#030605", "lang": "pt-BR",
                "icons": [{ "src": "/icone.svg", "sizes": "any", "type": "image/svg+xml" }, { "src": "/icone-512.png", "sizes": "512x512", "type": "image/png" }]
            });
            return responder(&conexao, "200 OK", "application/manifest+json", "", m.to_string().as_bytes());
        }
        if let Some((_, tipo, bytes)) = DE_CASA.iter().find(|(c, ..)| *c == req.caminho) {
            return responder(&conexao, "200 OK", tipo, "Cache-Control: public, max-age=31536000, immutable\r\n", bytes);
        }
    }
    let entrar = |conexao: &TcpStream| {
        let cookie = format!("Set-Cookie: t={}; Path=/; Max-Age=31536000; HttpOnly; SameSite=Strict\r\nLocation: /\r\n", casa.chave);
        responder(conexao, "303 See Other", "text/plain", &cookie, b"")
    };
    if !autorizado {
        if req.caminho.starts_with("/api/") {
            return devolver(&conexao, &Resposta::erro("401 Unauthorized", "sem chave"));
        }
        let digitado = req.param("codigo");
        let aviso = if digitado.is_empty() { String::new() } else {
            match conferir_codigo(&digitado, &codigo(&casa.chave)) {
                Ok(true) => return entrar(&conexao),
                Ok(false) => "Código errado. Confira na tela do Matrix.".to_string(),
                Err(s) => format!("Muitas tentativas. Espere {s} s."),
            }
        };
        return responder(&conexao, "401 Unauthorized", "text/html; charset=utf-8", CSP, pagina_codigo(&aviso).as_bytes());
    }
    // A chave veio no endereço: vira cookie e sai da barra (e do histórico).
    if na_consulta.is_some() && req.metodo == "GET" && !req.caminho.starts_with("/api/") {
        return entrar(&conexao);
    }
    match (req.metodo.as_str(), req.caminho.as_str()) {
        ("GET", "/") | ("GET", "/index.html") => responder(&conexao, "200 OK", "text/html; charset=utf-8", CSP, PAGINA.as_bytes()),
        ("GET", c) if c.starts_with("/captura/") => servir_captura(&conexao, &c["/captura/".len()..]),
        ("GET", c) if c.starts_with("/miniatura/") => servir_miniatura(&conexao, &c["/miniatura/".len()..]),
        ("GET", "/api/conquistas") => devolver(&conexao, &Resposta::json(conquistas_json())),
        ("GET", "/api/capturas") => devolver(&conexao, &Resposta::json(capturas_json())),
        _ => devolver(&conexao, &crate::celular_pc::atender(&req, &casa.matrix).unwrap_or_else(|| (casa.matrix)(&req))),
    }
}

const CSP: &str = "Content-Security-Policy: default-src 'self'; img-src * data: blob:; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; frame-ancestors 'none'\r\n";

fn devolver(conexao: &TcpStream, r: &Resposta) -> std::io::Result<()> {
    // O endereço vai num cabeçalho: nada de quebra de linha vinda de fora.
    let extra = if r.local.is_empty() || r.local.chars().any(char::is_control) { String::new() } else { format!("Location: {}\r\n", r.local) };
    responder(conexao, &r.status, &r.tipo, &extra, &r.corpo)
}

pub fn raiz_vitrine() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_default().join("Vitrine")
}

/// As conquistas que o Matrix guardou (ver `celular::lembrar_conquista`): o arquivo é lido
/// direto, então aparecem também com ele fechado.
pub const CONQUISTAS: &str = "conquistas-recentes.json";
const NO_CELULAR: usize = 50;

fn conquistas_json() -> serde_json::Value {
    let mut lista: Vec<serde_json::Value> = std::fs::read(raiz_vitrine().join(CONQUISTAS)).ok()
        .and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    lista.truncate(NO_CELULAR);
    serde_json::json!({ "conquistas": lista })
}

/* AS CAPTURAS são os arquivos que o Tungsten já grava (`game_capture::path`): imagens em
 * `Imagens\Vitrine` (.png) e vídeos em `Vídeos\Vitrine` (.mkv), com o instante no nome. */
fn pasta_conhecida(imagens: bool) -> Option<std::path::PathBuf> {
    use windows::Win32::{System::Com::CoTaskMemFree, UI::Shell::*};
    let id = if imagens { FOLDERID_Pictures } else { FOLDERID_Videos };
    unsafe {
        let valor = SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None).ok()?;
        let texto = valor.to_string().ok();
        CoTaskMemFree(Some(valor.0.cast()));
        texto.map(|t| std::path::PathBuf::from(t).join("Vitrine"))
    }
}

/// O começo do nome das capturas: o de agora e o do nome antigo do app, que continua valendo.
const CAPTURAS: [&str; 2] = ["Matrix-", "Tungsten-"];

/// Só `Matrix-<números>.png` ou `.mkv` (ou o nome antigo): o nome vem do celular e não sai da pasta.
fn nome_de_captura(nome: &str) -> Option<(&str, bool)> {
    let (base, ext) = nome.rsplit_once('.')?;
    let numeros = CAPTURAS.iter().find_map(|c| base.strip_prefix(c))?;
    if numeros.is_empty() || numeros.len() > 24 || !numeros.chars().all(|c| c.is_ascii_digit()) { return None; }
    match ext { "png" => Some((nome, true)), "mkv" => Some((nome, false)), _ => None }
}

fn capturas_json() -> serde_json::Value {
    let mut todas: Vec<(u128, serde_json::Value)> = Vec::new();
    for imagens in [true, false] {
        let Some(pasta) = pasta_conhecida(imagens) else { continue };
        for e in std::fs::read_dir(pasta).into_iter().flatten().flatten() {
            let nome = e.file_name().to_string_lossy().into_owned();
            let Some((_, imagem)) = nome_de_captura(&nome) else { continue };
            let tamanho = e.metadata().map(|m| m.len()).unwrap_or(0);
            // Gravação ainda aberta (ou vazia) não entra.
            if tamanho == 0 { continue; }
            let nanos: u128 = nome.split(['-', '.']).nth(1).and_then(|n| n.parse().ok()).unwrap_or(0);
            todas.push((nanos, serde_json::json!({
                "nome": nome, "tipo": if imagem { "imagem" } else { "video" }, "tamanho": tamanho,
                "quando": (nanos / 1_000_000) as u64,
            })));
        }
    }
    todas.sort_by(|a, b| b.0.cmp(&a.0));
    serde_json::json!({ "capturas": todas.into_iter().take(60).map(|(_, v)| v).collect::<Vec<_>>() })
}

fn servir_captura(mut conexao: &TcpStream, nome: &str) -> std::io::Result<()> {
    let Some((nome, imagem)) = nome_de_captura(nome) else { return responder(conexao, "404 Not Found", "text/plain", "", b"nao achei") };
    let Some(arquivo) = pasta_conhecida(imagem).map(|p| p.join(nome)) else { return responder(conexao, "404 Not Found", "text/plain", "", b"nao achei") };
    let Ok(mut f) = std::fs::File::open(&arquivo) else { return responder(conexao, "404 Not Found", "text/plain", "", b"nao achei") };
    let tamanho = f.metadata().map(|m| m.len()).unwrap_or(0);
    let (tipo, disposicao) = if imagem { ("image/png", "inline") } else { ("video/x-matroska", "attachment") };
    // O arquivo vai em pedaços: um vídeo de minutos tem centenas de MB.
    let _ = conexao.set_write_timeout(Some(Duration::from_secs(60)));
    write!(conexao, "HTTP/1.1 200 OK\r\nContent-Type: {tipo}\r\nContent-Length: {tamanho}\r\nContent-Disposition: {disposicao}; filename=\"{nome}\"\r\nCache-Control: private, max-age=86400\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n")?;
    std::io::copy(&mut f, &mut conexao)?;
    conexao.flush()
}

/* A MINIATURA DA GALERIA: a captura é um PNG 4K de 11 MB, e a galeria no celular baixaria
 * dezenas deles. Uma cópia de 480×270 em JPEG (uns 30 KB) fica em `miniaturas\`, feita na
 * primeira vez que o celular pede, pelo WIC do Windows. */
fn miniatura(nome: &str) -> Option<std::path::PathBuf> {
    let (nome, true) = nome_de_captura(nome)? else { return None };
    let pasta = raiz_vitrine().join("miniaturas");
    let destino = pasta.join(format!("{}.jpg", nome.trim_end_matches(".png")));
    if destino.is_file() { return Some(destino); }
    let origem = pasta_conhecida(true)?.join(nome);
    std::fs::create_dir_all(&pasta).ok()?;
    // Uma por ligação: dois celulares pedindo a mesma não escrevem no mesmo arquivo.
    static N: AtomicUsize = AtomicUsize::new(0);
    let temp = pasta.join(format!("{}-{}.tmp", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    if unsafe { encolher(&origem, &temp, 480, 270) }.is_err() { let _ = std::fs::remove_file(&temp); return None; }
    std::fs::rename(&temp, &destino).ok()?;
    Some(destino)
}

unsafe fn encolher(de: &std::path::Path, para: &std::path::Path, w: u32, h: u32) -> windows::core::Result<()> {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let fabrica: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
    let quadro = fabrica.CreateDecoderFromFilename(&HSTRING::from(de.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
    let menor = fabrica.CreateBitmapScaler()?;
    menor.Initialize(&quadro, w, h, WICBitmapInterpolationModeFant)?;
    let cor = fabrica.CreateFormatConverter()?;
    cor.Initialize(&menor, &GUID_WICPixelFormat24bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
    let arquivo = fabrica.CreateStream()?;
    arquivo.InitializeFromFilename(&HSTRING::from(para.as_os_str()), GENERIC_WRITE.0)?;
    let jpeg = fabrica.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
    jpeg.Initialize(&arquivo, WICBitmapEncoderNoCache)?;
    let (mut saida, mut opcoes) = (None, None);
    jpeg.CreateNewFrame(&mut saida, &mut opcoes)?;
    let saida = saida.ok_or_else(windows::core::Error::from_win32)?;
    saida.Initialize(opcoes.as_ref())?;
    saida.SetSize(w, h)?;
    let mut formato = GUID_WICPixelFormat24bppBGR;
    saida.SetPixelFormat(&mut formato)?;
    saida.WriteSource(&cor, std::ptr::null())?;
    saida.Commit()?;
    jpeg.Commit()
}

fn servir_miniatura(conexao: &TcpStream, nome: &str) -> std::io::Result<()> {
    match miniatura(nome).and_then(|m| std::fs::read(m).ok()) {
        Some(jpeg) => responder(conexao, "200 OK", "image/jpeg", "", &jpeg),
        None => responder(conexao, "404 Not Found", "text/plain", "", b"sem miniatura"),
    }
}

const ICONE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96"><rect width="96" height="96" rx="22" fill="#0a110d"/><rect x="18" y="18" width="10" height="10" rx="2.4" fill="#b9ffd6"/><rect x="68" y="18" width="10" height="10" rx="2.4" fill="#b9ffd6"/><rect x="18" y="30.5" width="10" height="10" rx="2.4" fill="#7dfcb6"/><rect x="30.5" y="30.5" width="10" height="10" rx="2.4" fill="#7dfcb6"/><rect x="55.5" y="30.5" width="10" height="10" rx="2.4" fill="#7dfcb6"/><rect x="68" y="30.5" width="10" height="10" rx="2.4" fill="#7dfcb6"/><rect x="18" y="43" width="10" height="10" rx="2.4" fill="#37ea84"/><rect x="43" y="43" width="10" height="10" rx="2.4" fill="#37ea84"/><rect x="68" y="43" width="10" height="10" rx="2.4" fill="#37ea84"/><rect x="18" y="55.5" width="10" height="10" rx="2.4" fill="#1ccb6c"/><rect x="68" y="55.5" width="10" height="10" rx="2.4" fill="#1ccb6c"/><rect x="18" y="68" width="10" height="10" rx="2.4" fill="#0c9550"/><rect x="68" y="68" width="10" height="10" rx="2.4" fill="#0c9550"/></svg>"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_a_rede_de_casa_entra() {
        for ok in ["127.0.0.1", "192.168.1.20", "10.0.0.5", "172.20.1.1", "169.254.3.3", "::1", "fe80::1", "fd00::5", "::ffff:192.168.0.9"] {
            assert!(da_rede_local(ok.parse().unwrap()), "{ok}");
        }
        for nao in ["8.8.8.8", "172.32.0.1", "100.64.0.1", "2001:4860::8888", "::ffff:8.8.8.8"] {
            assert!(!da_rede_local(nao.parse().unwrap()), "{nao}");
        }
    }

    #[test]
    fn a_consulta_vem_decodificada() {
        let c = decodificar_consulta("q=hollow+knight&aba=cat%C3%A1logo&x=%ZZ&t=");
        assert_eq!(c[0], ("q".into(), "hollow knight".into()));
        assert_eq!(c[1], ("aba".into(), "catálogo".into()));
        assert_eq!(c[2], ("x".into(), "%ZZ".into()));
        assert_eq!(c[3], ("t".into(), "".into()));
        assert_eq!(porcento("100%"), "100%");
    }

    #[test]
    #[ignore = "lê as placas de rede deste PC"]
    fn o_endereco_e_o_da_rede_de_casa() {
        let ip = unsafe { ip_da_placa() };
        println!("{ip:?}");
        assert!(ip.is_some_and(|ip| ip.is_private()));
    }

    #[test]
    fn o_codigo_sai_da_chave_e_trava_depois_de_5_erros() {
        let c = codigo("b06b96784a8cbd9db0bf7604db4b0dce");
        assert_eq!(c.len(), 6);
        assert_eq!(c, codigo("b06b96784a8cbd9db0bf7604db4b0dce"));
        assert_eq!(conferir_codigo(&c, &c), Ok(true));
        for _ in 0..4 { assert_eq!(conferir_codigo("000000x", "123456"), Ok(false)); }
        assert_eq!(conferir_codigo("000000", "123456"), Ok(false));
        assert!(conferir_codigo("123456", "123456").is_err(), "travado: nem o certo entra");
        *ERROS.lock().unwrap() = (0, None);
        assert_eq!(conferir_codigo("12 34 56", "123456"), Ok(true));
    }

    #[test]
    fn so_as_nossas_capturas_saem_da_pasta() {
        assert_eq!(nome_de_captura("Matrix-1794619066389362800.png"), Some(("Matrix-1794619066389362800.png", true)));
        assert_eq!(nome_de_captura("Matrix-17.mkv").map(|n| n.1), Some(false));
        assert_eq!(nome_de_captura("Tungsten-17.mkv").map(|n| n.1), Some(false), "as feitas com o nome antigo continuam na lista");
        for ruim in ["..\\..\\x.png", "Matrix-12.capture.log", "Matrix-.png", "Matrix-1a.png", "outro-1.png", "Matrix-1.png/..", "Matrix-1.exe"] {
            assert_eq!(nome_de_captura(ruim), None, "{ruim}");
        }
    }

    /// A miniatura de uma captura de verdade deste PC sai pequena e é JPEG.
    #[test]
    #[ignore = "lê as capturas em Imagens\\Vitrine deste PC"]
    fn a_miniatura_e_pequena() {
        let pasta = pasta_conhecida(true).expect("sem Imagens");
        let nome = std::fs::read_dir(pasta).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned())
            .find(|n| n.ends_with(".png") && nome_de_captura(n).is_some()).expect("nenhuma captura");
        let m = miniatura(&nome).expect("não fiz a miniatura");
        let b = std::fs::read(&m).unwrap();
        println!("{} -> {} bytes", nome, b.len());
        assert!(b.starts_with(&[0xFF, 0xD8]) && b.len() < 200_000);
    }

    #[test]
    fn a_chave_confere_inteira() {
        assert!(mesma_chave("abc123", "abc123"));
        assert!(!mesma_chave("abc123", "abc124"));
        assert!(!mesma_chave("abc", "abc123"));
    }
}
