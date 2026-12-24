//! A biblioteca e os downloads do Tungsten no celular, por uma página na rede de casa.
//!
//! O QUE O CELULAR VÊ É O QUE A TELA TEM: o servidor não guarda cópia de nada. Cada pedido
//! vira um `Pedido` com um canal de resposta, a tela acorda (`wake::notify`), responde no
//! próprio laço com a biblioteca e a fila de verdade, e o servidor devolve. Baixar pelo
//! celular entra no mesmo caminho do botão Baixar da ficha; pausar e cancelar, no mesmo da
//! tela de Downloads.
//!
//! SÓ NA REDE DE CASA E SÓ COM A CHAVE: o servidor recusa endereço que não seja da rede
//! local (10/8, 172.16/12, 192.168/16, 169.254/16, o próprio PC e os equivalentes IPv6), e
//! toda chamada precisa da chave guardada em `%LOCALAPPDATA%\Vitrine\celular.txt`. O endereço
//! com a chave (`http://<ip>:8370/?t=<chave>`) entra uma vez; a página guarda a chave num
//! cookie e tira ela da barra de endereço.
//!
//! HTTP NA MÃO, uma linha de execução por conexão: são um ou dois celulares, pedidos
//! pequenos, e nada justifica um servidor inteiro como dependência.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::sync::mpsc;
use std::time::Duration;

pub const PORTA: u16 = 8370;
const PAGINA: &str = include_str!("celular.html");

/// O que o celular pede à tela. A resposta volta, já em JSON, pelo canal.
pub enum Pedido {
    /// A biblioteca: aba ("todos", "instalados", "xbox", "steam", "catalogo"), busca e a
    /// partir de qual (para rolar sem fim).
    Lista { aba: String, busca: String, desde: usize, n: usize },
    /// Um jogo, com as opções de download quando é do catálogo.
    Jogo { i: usize },
    Downloads,
    /// Baixar o jogo `i` (o título confere que é o mesmo); `uri` é a opção escolhida no catálogo.
    Baixar { i: usize, titulo: String, uri: Option<String> },
    /// A ação da linha de download: a principal (pausar, retomar, tentar de novo) ou cancelar.
    Download { id: u64, cancelar: bool },
    /// Abrir o jogo instalado `i` no PC, como o Jogar da ficha.
    Jogar { i: usize, titulo: String },
    /// O que está aberto agora e se está gravando.
    Agora,
    /// Captura de tela (`gravar = false`) ou começar/parar a gravação do jogo aberto.
    Capturar { gravar: bool },
}

pub struct Servidor {
    pedidos: mpsc::Receiver<(Pedido, mpsc::Sender<serde_json::Value>)>,
    /// O endereço para abrir no celular, com a chave.
    pub endereco: String,
    /// O endereço sem a chave (`http://192.168.88.11:8370`), para mostrar na tela.
    pub endereco_curto: String,
    /// O código de 6 dígitos que o celular pede na primeira vez.
    pub codigo: String,
    /// Desligar pelas Configurações: o laço de conexões sai e a porta fecha.
    parar: std::sync::Arc<std::sync::atomic::AtomicBool>,
    porta: u16,
}

impl Drop for Servidor {
    /// O `accept` está parado esperando: uma conexão de dentro acorda o laço, que vê a ordem
    /// e solta a porta. Sem isso a porta seguiria aberta até fechar o Tungsten.
    fn drop(&mut self) {
        self.parar.store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = TcpStream::connect_timeout(&(std::net::Ipv4Addr::LOCALHOST, self.porta).into(), std::time::Duration::from_millis(500));
    }
}

impl Servidor {
    /// Liga o servidor. `None` quando a porta não abre (outro programa nela).
    pub fn start() -> Option<Self> {
        Self::start_na(PORTA)
    }

    fn start_na(porta: u16) -> Option<Self> {
        let chave = chave();
        let ouvinte = TcpListener::bind(("0.0.0.0", porta)).map_err(|e| eprintln!("celular: porta {porta}: {e}")).ok()?;
        let (envia, pedidos) = mpsc::channel();
        // A porta de verdade: o teste usa outra e não mexe no firewall nem no arquivo.
        let real = porta == PORTA;
        if real { let _ = std::thread::Builder::new().name("vitrine-celular-firewall".into()).spawn(liberar_no_firewall); }
        let endereco_curto = format!("http://{}:{porta}", ip_local().map_or("localhost".into(), |ip| ip.to_string()));
        let endereco = format!("{endereco_curto}/?t={chave}");
        let codigo = codigo(&chave);
        let raiz = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_default().join("Vitrine");
        if real { let _ = std::fs::write(raiz.join("celular-endereco.txt"), format!("{endereco}\r\ncódigo: {codigo}\r\n")); }
        let parar = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let parar_laco = parar.clone();
        let _ = std::thread::Builder::new().name("vitrine-celular".into()).spawn(move || {
            for conexao in ouvinte.incoming().flatten() {
                if parar_laco.load(std::sync::atomic::Ordering::SeqCst) { break; }
                let (envia, chave) = (envia.clone(), chave.clone());
                let _ = std::thread::Builder::new().name("vitrine-celular-conexao".into())
                    .spawn(move || { let _ = atender(conexao, &chave, &envia); });
            }
        });
        Some(Self { pedidos, endereco, endereco_curto, codigo, parar, porta })
    }

    /// O próximo pedido do celular, se houver. A tela chama a cada volta do laço.
    pub fn proximo(&self) -> Option<(Pedido, mpsc::Sender<serde_json::Value>)> {
        self.pedidos.try_recv().ok()
    }
}

/// A regra do firewall para o celular, quando falta.
///
/// O INSTALADOR CRIA A REGRA, MAS A ATUALIZAÇÃO PELO MENU NÃO RODA O INSTALADOR: quem veio
/// de uma versão anterior pelo Dashboard ficaria com o celular barrado pelo Windows. O
/// Tungsten abre como administrador (`elevacao.rs`), então ele mesmo cria a regra: porta
/// 8370, só a sub-rede local, o mesmo nome do instalador (que a apaga ao desinstalar).
fn liberar_no_firewall() {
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
fn codigo(chave: &str) -> String {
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
fn chave() -> String {
    let raiz = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_default().join("Vitrine");
    let arquivo = raiz.join("celular.txt");
    if let Ok(t) = std::fs::read_to_string(&arquivo) {
        let t = t.trim().to_string();
        if t.len() >= 16 && t.chars().all(|c| c.is_ascii_hexdigit()) { return t; }
    }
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
    let _ = std::fs::write(&arquivo, &nova);
    nova
}

/// O endereço deste PC na rede de casa: o da placa Ethernet ou Wi-Fi com gateway.
///
/// NÃO É A ROTA DE SAÍDA: com uma VPN ligada (ProtonVPN, neste PC), a rota padrão é o túnel
/// e o endereço dele (`10.2.0.2`) não existe para o celular no Wi-Fi. Túnel e placa virtual
/// (VMware, Hyper-V, VirtualBox) ficam de fora; sem placa assim, cai na rota de saída.
fn ip_local() -> Option<IpAddr> {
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

struct Requisicao {
    metodo: String,
    caminho: String,
    consulta: Vec<(String, String)>,
    cookie_chave: Option<String>,
    corpo: Vec<u8>,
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
    Some(Requisicao { metodo, caminho: caminho.to_string(), consulta: decodificar_consulta(consulta), cookie_chave, corpo })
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
    write!(conexao, "HTTP/1.1 {status}\r\nContent-Type: {tipo}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n{extra}\r\n", corpo.len())?;
    conexao.write_all(corpo)?;
    conexao.flush()
}

fn json(conexao: &TcpStream, status: &str, v: &serde_json::Value) -> std::io::Result<()> {
    responder(conexao, status, "application/json; charset=utf-8", "", v.to_string().as_bytes())
}

/// Comparação em tempo constante: a chave não vaza pelo tempo de resposta.
fn mesma_chave(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// A página que pede o código, com o aviso de erro quando houver.
fn pagina_codigo(aviso: &str) -> String {
    let aviso = if aviso.is_empty() { String::new() } else { format!(r#"<p class="e">{aviso}</p>"#) };
    format!(r##"<!doctype html><html lang="pt-BR"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="theme-color" content="#060a08"><title>Matrix</title><style>
body{{margin:0;min-height:100vh;display:grid;place-items:center;background:#060a08;color:#f1faf4;font:16px system-ui,-apple-system,sans-serif;padding:24px;box-sizing:border-box}}
form{{width:100%;max-width:340px;text-align:center}}h1{{font-size:24px;margin:0 0 8px}}p{{color:#a9bdb1;line-height:1.5;margin:0 0 22px}}
input{{width:100%;box-sizing:border-box;height:64px;border-radius:16px;border:1px solid #22342a;background:#101a15;color:#f1faf4;font:700 30px ui-monospace,monospace;letter-spacing:10px;text-align:center;outline:0}}
input:focus{{border-color:#2cf085}}button{{margin-top:14px;width:100%;height:52px;border:0;border-radius:14px;background:#2cf085;color:#060a08;font:700 16px system-ui,sans-serif}}
.e{{color:#ff6b6b;margin:14px 0 0}}</style></head><body><form method="get" action="/">
<h1>Matrix</h1><p>Digite o código de 6 dígitos que aparece no Matrix, na TV ou no PC.</p>
<input name="codigo" inputmode="numeric" pattern="[0-9]*" maxlength="6" autocomplete="one-time-code" autofocus required>
<button>Entrar</button>{aviso}</form></body></html>"##)
}

fn atender(conexao: TcpStream, chave: &str, envia: &mpsc::Sender<(Pedido, mpsc::Sender<serde_json::Value>)>) -> std::io::Result<()> {
    let _ = conexao.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = conexao.set_write_timeout(Some(Duration::from_secs(10)));
    if !conexao.peer_addr().is_ok_and(|a| da_rede_local(a.ip())) {
        return Ok(());
    }
    let Some(req) = ler(&conexao) else { return responder(&conexao, "400 Bad Request", "text/plain", "", b"pedido invalido") };
    let na_consulta = req.consulta.iter().find(|(k, _)| k == "t").map(|(_, v)| v.as_str());
    let autorizado = na_consulta.or(req.cookie_chave.as_deref()).is_some_and(|t| mesma_chave(t, chave));
    let param = |nome: &str| req.consulta.iter().find(|(k, _)| k == nome).map(|(_, v)| v.clone()).unwrap_or_default();

    match (req.metodo.as_str(), req.caminho.as_str()) {
        ("GET", "/manifest.webmanifest") => {
            let m = serde_json::json!({
                "name": "Matrix", "short_name": "Matrix", "start_url": "/", "display": "standalone",
                "background_color": "#060a08", "theme_color": "#060a08",
                "icons": [{ "src": "/icone.svg", "sizes": "any", "type": "image/svg+xml" }]
            });
            return responder(&conexao, "200 OK", "application/manifest+json", "", m.to_string().as_bytes());
        }
        ("GET", "/icone.svg") => {
            return responder(&conexao, "200 OK", "image/svg+xml", "", ICONE.as_bytes());
        }
        _ => {}
    }
    let entrar = |conexao: &TcpStream| {
        let cookie = format!("Set-Cookie: t={chave}; Path=/; Max-Age=31536000; HttpOnly; SameSite=Strict\r\nLocation: /\r\n");
        responder(conexao, "303 See Other", "text/plain", &cookie, b"")
    };
    if !autorizado {
        if req.caminho.starts_with("/api/") {
            return json(&conexao, "401 Unauthorized", &serde_json::json!({ "erro": "sem chave" }));
        }
        let digitado = param("codigo");
        let aviso = if digitado.is_empty() { String::new() } else {
            match conferir_codigo(&digitado, &codigo(chave)) {
                Ok(true) => return entrar(&conexao),
                Ok(false) => "Código errado. Confira na tela do Matrix.".to_string(),
                Err(s) => format!("Muitas tentativas. Espere {s} s."),
            }
        };
        return responder(&conexao, "401 Unauthorized", "text/html; charset=utf-8", "", pagina_codigo(&aviso).as_bytes());
    }
    // A chave veio no endereço: vira cookie e sai da barra (e do histórico).
    if na_consulta.is_some() && req.metodo == "GET" && !req.caminho.starts_with("/api/") {
        return entrar(&conexao);
    }
    let corpo: serde_json::Value = serde_json::from_slice(&req.corpo).unwrap_or_default();
    let pedido = match (req.metodo.as_str(), req.caminho.as_str()) {
        ("GET", "/") | ("GET", "/index.html") => {
            return responder(&conexao, "200 OK", "text/html; charset=utf-8",
                "Content-Security-Policy: default-src 'self'; img-src * data:; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'\r\n",
                PAGINA.as_bytes());
        }
        ("GET", "/api/lista") => Pedido::Lista {
            aba: param("aba"), busca: param("q"), desde: param("desde").parse().unwrap_or(0),
            n: param("n").parse().unwrap_or(60).clamp(1, 400),
        },
        ("GET", "/api/jogo") => Pedido::Jogo { i: param("i").parse().unwrap_or(usize::MAX) },
        ("GET", "/api/downloads") => Pedido::Downloads,
        ("POST", "/api/baixar") => Pedido::Baixar {
            i: corpo["i"].as_u64().map_or(usize::MAX, |v| v as usize),
            titulo: corpo["titulo"].as_str().unwrap_or_default().to_string(),
            uri: corpo["uri"].as_str().filter(|u| !u.is_empty()).map(str::to_string),
        },
        ("GET", "/api/conquistas") => return json(&conexao, "200 OK", &conquistas_json()),
        ("GET", "/api/capturas") => return json(&conexao, "200 OK", &capturas_json()),
        ("GET", c) if c.starts_with("/captura/") => return servir_captura(&conexao, &c["/captura/".len()..]),
        ("GET", c) if c.starts_with("/miniatura/") => return servir_miniatura(&conexao, &c["/miniatura/".len()..]),
        ("GET", c) if c.starts_with("/capa-da-loja/") => return servir_capa_da_loja(&conexao, &c["/capa-da-loja/".len()..]),
        ("GET", "/api/agora") => Pedido::Agora,
        // O gerenciador de tarefas não passa pela tela: lê e encerra direto (ver `processos.rs`).
        ("GET", "/api/processos") => return json(&conexao, "200 OK", &crate::processos::listar()),
        ("POST", "/api/encerrar") => {
            let exe = corpo["exe"].as_str().unwrap_or_default();
            let pids: Vec<u32> = corpo["pids"].as_array().into_iter().flatten().filter_map(|p| p.as_u64()).map(|p| p as u32).take(512).collect();
            return match crate::processos::encerrar(exe, &pids) {
                Ok((n, 0)) => json(&conexao, "200 OK", &serde_json::json!({ "ok": true, "status": if n == 1 { format!("{exe} encerrado") } else { format!("{n} processos de {exe} encerrados") } })),
                Ok((n, f)) => json(&conexao, "200 OK", &serde_json::json!({ "ok": true, "status": format!("{n} encerrados; {f} o Windows não deixou encerrar") })),
                Err(e) => json(&conexao, "422 Unprocessable Entity", &serde_json::json!({ "erro": e })),
            };
        }
        ("POST", "/api/jogar") => Pedido::Jogar {
            i: corpo["i"].as_u64().map_or(usize::MAX, |v| v as usize),
            titulo: corpo["titulo"].as_str().unwrap_or_default().to_string(),
        },
        ("POST", "/api/capturar") => Pedido::Capturar { gravar: corpo["gravar"].as_bool().unwrap_or(false) },
        ("POST", "/api/download") => {
            // O id vai como texto: 64 bits não cabem num número do JavaScript.
            let Some(id) = corpo["id"].as_str().and_then(|s| s.parse().ok()) else {
                return json(&conexao, "400 Bad Request", &serde_json::json!({ "erro": "download sem id" }));
            };
            Pedido::Download { id, cancelar: corpo["acao"].as_str() == Some("cancelar") }
        }
        _ => return responder(&conexao, "404 Not Found", "text/plain", "", b"nao achei"),
    };
    let (resposta, recebe) = mpsc::channel();
    if envia.send((pedido, resposta)).is_err() {
        return json(&conexao, "503 Service Unavailable", &serde_json::json!({ "erro": "o Matrix está fechando" }));
    }
    crate::wake::notify();
    match recebe.recv_timeout(Duration::from_secs(8)) {
        Ok(v) => json(&conexao, if v.get("erro").is_some() { "422 Unprocessable Entity" } else { "200 OK" }, &v),
        Err(_) => json(&conexao, "503 Service Unavailable", &serde_json::json!({ "erro": "o Matrix não respondeu (está ocupado?)" })),
    }
}

/// O endereço da capa que o celular busca sozinho na internet: a chave da capa quando é
/// um endereço, ou a arte da Steam pelo número do jogo.
pub fn capa(lib: &crate::library::Library, i: usize) -> String {
    let chave = lib.cover_key(i);
    if chave.starts_with("https://") || chave.starts_with("http://") { return chave.to_string(); }
    if let Some(resto) = chave.strip_prefix("//") { return format!("https://{resto}"); }
    if lib.source[i] == crate::library::Source::Steam && lib.title_id[i] > 0 {
        return format!("https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/{}/library_600x900.jpg", lib.title_id[i]);
    }
    String::new()
}

/// Dá para pedir o download deste jogo daqui (catálogo, ou jogo da conta Xbox/Steam ainda
/// não instalado e sem download andando)?
pub fn pode_baixar(lib: &crate::library::Library, i: usize) -> bool {
    use crate::library::Source;
    let alvo = lib.target(i);
    let parado = lib.baixando[i] > 100 && !lib.instalado(i);
    match lib.source[i] {
        Source::Catalogue => true,
        Source::Xbox => parado && alvo.starts_with(crate::xbox_loja::PREFIXO),
        Source::Steam => parado && alvo.starts_with(crate::steam_loja::PREFIXO),
        _ => false,
    }
}

/// O número da Steam de um endereço fixo da arte em pé (`…/steam/apps/{n}/library_600x900.jpg`),
/// ou 0. Com ele a página sabe a quem pedir a arte quando o endereço fixo falha (ver
/// `servir_capa_da_loja`).
fn numero_da_capa_fixa(url: &str) -> u32 {
    url.strip_suffix("/library_600x900.jpg").and_then(|r| r.rsplit_once("/steam/apps/")).and_then(|(_, n)| n.parse().ok()).unwrap_or(0)
}

/// Um jogo da biblioteca como o celular o desenha.
pub fn jogo_json(lib: &crate::library::Library, i: usize) -> serde_json::Value {
    let estado = if lib.instalado(i) { "instalado" } else if lib.baixando[i] <= 100 { "baixando" } else { "" };
    let capa = capa(lib, i);
    serde_json::json!({
        "i": i, "titulo": lib.title(i), "fonte": lib.source[i].label(), "estado": estado,
        "pct": if lib.baixando[i] <= 100 { lib.baixando[i] } else { 0 },
        "loja": numero_da_capa_fixa(&capa), "capa": capa, "pode_baixar": pode_baixar(lib, i),
    })
}

/// A arte em pé que a loja dá para o jogo, para a página que não achou a do endereço fixo.
///
/// O JOGO NOVO SÓ TEM A ARTE NO CAMINHO COM HASH (ver `steam::artes_da_loja`): o Tungsten
/// acha a do Phantom Blade Zero pela loja e a guarda no cache dele, mas o celular busca a
/// capa sozinho, no endereço fixo, e ficava com as iniciais. Aqui a loja é perguntada uma
/// vez por jogo enquanto o Tungsten está aberto, e a página vai para onde ela disse.
fn servir_capa_da_loja(conexao: &TcpStream, numero: &str) -> std::io::Result<()> {
    static ACHADAS: std::sync::Mutex<Option<std::collections::HashMap<u32, Option<String>>>> = std::sync::Mutex::new(None);
    let Some(appid) = numero.parse::<u32>().ok().filter(|n| *n > 0) else {
        return responder(conexao, "404 Not Found", "text/plain", "", b"sem capa");
    };
    let guardada = ACHADAS.lock().ok().and_then(|a| a.as_ref()?.get(&appid).cloned());
    let achada = match guardada {
        Some(achada) => achada,
        None => {
            let perguntar = || -> Result<Option<String>, ()> {
                let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| ())?;
                let cliente = reqwest::Client::builder()
                    .timeout(Duration::from_secs(8))
                    .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION")))
                    .build()
                    .map_err(|_| ())?;
                let achadas = rt.block_on(crate::steam::arte_na_loja(&cliente, appid, &crate::steam::CHAVES_DA_CAPA))?;
                // O endereço vai num cabeçalho: nada de quebra de linha vinda de fora.
                Ok(achadas.into_iter().flatten().find(|u| !u.chars().any(char::is_control)))
            };
            match perguntar() {
                Ok(achada) => {
                    if let Ok(mut a) = ACHADAS.lock() {
                        a.get_or_insert_with(Default::default).insert(appid, achada.clone());
                    }
                    achada
                }
                // A loja não respondeu: nada guardado, o próximo pedido pergunta de novo.
                Err(()) => None,
            }
        }
    };
    match achada {
        Some(url) => responder(conexao, "302 Found", "text/plain", &format!("Location: {url}\r\n"), b""),
        None => responder(conexao, "404 Not Found", "text/plain", "", b"sem capa"),
    }
}

/// Uma linha da tela de Downloads como o celular a desenha. O id vai como texto: 64 bits
/// não cabem num número do JavaScript.
pub fn download_json(l: &crate::layout::DownloadRow) -> serde_json::Value {
    serde_json::json!({
        "id": l.id.to_string(), "titulo": l.titulo, "rotulo": l.rotulo, "tamanho": l.tamanho,
        "percentual": l.percentual, "velocidade": l.velocidade, "falta": l.falta, "motivo": l.motivo,
        "caminho": l.caminho, "fracao": l.fracao.clamp(0.0, 1.0), "cor": l.cor,
    })
}

fn raiz_vitrine() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_default().join("Vitrine")
}

/* AS CONQUISTAS RECENTES: o Tungsten só as mostrava na notificação, e nada guardava a
 * lista. As últimas 50 ficam em `conquistas-recentes.json`, a mais nova primeiro, com o
 * jogo e a hora; o celular lê o arquivo direto, sem passar pela tela. */
const CONQUISTAS: &str = "conquistas-recentes.json";
/// O histórico do perfil (aba "Recentes") vai até 500; o celular continua recebendo as 50 últimas.
const MAX_CONQUISTAS: usize = 500;
const NO_CELULAR: usize = 50;
static GRAVANDO_CONQUISTAS: std::sync::Mutex<()> = std::sync::Mutex::new(());
/// Sobe a cada conquista gravada: a aba "Recentes" do perfil relê o arquivo só quando muda.
static VERSAO_CONQUISTAS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Uma conquista do histórico, como `lembrar_conquista` grava.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct Recente {
    pub chave: String,
    pub titulo: String,
    pub descricao: String,
    pub icone: String,
    pub gamerscore: i64,
    pub jogo: String,
    /// Milissegundos desde 1970 (UTC).
    pub quando: u64,
    pub origem: String,
}

pub fn versao_conquistas() -> u64 {
    VERSAO_CONQUISTAS.load(std::sync::atomic::Ordering::Relaxed)
}

/// O histórico inteiro, a mais nova primeiro. Uma entrada estragada não derruba as outras.
pub fn conquistas_recentes() -> Vec<Recente> {
    let _trava = GRAVANDO_CONQUISTAS.lock().unwrap_or_else(|e| e.into_inner());
    ler_recentes(&std::fs::read(raiz_vitrine().join(CONQUISTAS)).unwrap_or_default())
}

fn ler_recentes(bytes: &[u8]) -> Vec<Recente> {
    let lista: Vec<serde_json::Value> = serde_json::from_slice(bytes).unwrap_or_default();
    let mut out: Vec<Recente> = lista.into_iter().filter_map(|v| serde_json::from_value(v).ok()).filter(|r: &Recente| !r.titulo.is_empty()).collect();
    // Gravadas sempre no topo, mas a ordem é a do desbloqueio: o relógio manda.
    out.sort_by(|a, b| b.quando.cmp(&a.quando));
    out
}

/// Guarda uma conquista que acabou de sair na tela. As de teste e de prévia não entram.
pub fn lembrar_conquista(e: &crate::achievement_watch::Earned, jogo: &str) {
    if e.key.starts_with("teste-") || e.key == "preview-only" || e.title.trim().is_empty() { return; }
    let _trava = GRAVANDO_CONQUISTAS.lock().unwrap_or_else(|e| e.into_inner());
    let arquivo = raiz_vitrine().join(CONQUISTAS);
    let mut lista: Vec<serde_json::Value> = std::fs::read(&arquivo).ok()
        .and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let quando = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    por_nas_recentes(&mut lista, e, jogo, quando);
    let temp = arquivo.with_extension("json.tmp");
    if std::fs::write(&temp, serde_json::to_vec(&lista).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(&temp, &arquivo);
    }
    VERSAO_CONQUISTAS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// Uma entrada por chave, a mais nova no topo.
///
/// A CONFIRMAÇÃO DO XBOX É DA MESMA CONQUISTA, e não uma nova: ela pode chegar dias depois
/// (a fila de quem estava sem rede), com outro jogo aberto ou nenhum. A entrada guarda o jogo
/// e a hora em que foi ganha, no lugar dela; antes ia para o topo, com o jogo errado.
fn por_nas_recentes(lista: &mut Vec<serde_json::Value>, e: &crate::achievement_watch::Earned, jogo: &str, agora: u64) {
    let mut nova = serde_json::json!({
        "chave": e.key, "titulo": e.title, "descricao": e.description, "icone": e.icon_url,
        "gamerscore": e.gamerscore, "jogo": jogo, "quando": agora, "origem": origem(e),
    });
    let antes = lista.iter().position(|c| c["chave"].as_str() == Some(e.key.as_str()));
    match antes {
        Some(i) if e.xbox_confirmed => {
            for campo in ["jogo", "quando"] {
                let v = &lista[i][campo];
                if v.as_str().is_some_and(|s| !s.is_empty()) || v.as_u64().is_some() { nova[campo] = v.clone(); }
            }
            lista[i] = nova;
        }
        _ => {
            if let Some(i) = antes { lista.remove(i); }
            lista.insert(0, nova);
        }
    }
    lista.truncate(MAX_CONQUISTAS);
}

/// De onde veio a conquista, pela chave de cada vigia. Procurava "retro" no começo, e a do
/// RetroAchievements começa com "ra:": ela, os troféus do PS3, as do Xenia e as do Switch
/// apareciam no celular como "Steam".
fn origem(e: &crate::achievement_watch::Earned) -> &'static str {
    match e.key.split(':').next().unwrap_or("") {
        "xbox" => "Xbox",
        "ra" => "RetroAchievements",
        "ps3" => "PlayStation 3",
        "x360" => "Xbox 360",
        "switch" => "Switch",
        "emu" => "Emulador",
        _ if e.xbox_title.is_some() => "Xbox",
        _ => "Steam",
    }
}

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
 * primeira vez que o celular pede, pelo WIC do Windows (o mesmo das artes dos atalhos). */
fn miniatura(nome: &str) -> Option<std::path::PathBuf> {
    let (nome, true) = nome_de_captura(nome)? else { return None };
    let pasta = raiz_vitrine().join("miniaturas");
    let destino = pasta.join(format!("{}.jpg", nome.trim_end_matches(".png")));
    if destino.is_file() { return Some(destino); }
    let bytes = std::fs::read(pasta_conhecida(true)?.join(nome)).ok()?;
    crate::covers::init_com();
    let (w, h) = (480u32, 270u32);
    let rgba = crate::covers::decode_to_rgba(&bytes, w, h).ok()?;
    let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    std::fs::create_dir_all(&pasta).ok()?;
    let temp = destino.with_extension("tmp");
    if !crate::atalhos::gravar_jpeg(&temp, w, h, &rgb) { let _ = std::fs::remove_file(&temp); return None; }
    std::fs::rename(&temp, &destino).ok()?;
    Some(destino)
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
    fn recentes_em_ordem_de_desbloqueio_e_sem_entrada_estragada() {
        let json = br#"[
            {"chave":"a","titulo":"Primeira","jogo":"X","quando":100,"gamerscore":10,"origem":"Steam"},
            {"chave":"b","titulo":"Segunda","jogo":"Y","quando":300},
            {"chave":"c","titulo":"","quando":200},
            {"chave":"d","titulo":"Estragada","quando":"ontem"},
            {"chave":"e","titulo":"Terceira","quando":200,"icone":"http://i"}
        ]"#;
        let r = ler_recentes(json);
        assert_eq!(r.iter().map(|r| r.chave.as_str()).collect::<Vec<_>>(), ["b", "e", "a"]);
        assert_eq!((r[2].gamerscore, r[2].origem.as_str(), r[2].jogo.as_str()), (10, "Steam", "X"));
        assert!(ler_recentes(b"").is_empty());
        assert!(ler_recentes(b"{}").is_empty());
    }

    #[test]
    fn a_confirmacao_do_xbox_nao_muda_o_jogo_nem_a_hora() {
        let e = |key: &str, confirmada: bool, gs: u32| crate::achievement_watch::Earned { key: key.into(), title: "T".into(), description: String::new(),
            icon_url: String::new(), xbox_title: Some(1), xbox_account: String::new(), xbox_confirmed: confirmada, gamerscore: gs };
        let mut l = Vec::new();
        por_nas_recentes(&mut l, &e("repack:1:A", false, 0), "Jogo A", 100);
        por_nas_recentes(&mut l, &e("repack:2:B", false, 0), "Jogo B", 200);
        por_nas_recentes(&mut l, &e("repack:1:A", true, 25), "Jogo B", 900);
        let ver = |l: &[serde_json::Value]| l.iter().map(|c| format!("{} {} {}", c["jogo"].as_str().unwrap(), c["quando"], c["gamerscore"])).collect::<Vec<_>>();
        assert_eq!(ver(&l), ["Jogo B 200 0", "Jogo A 100 25"]);
        // Sem confirmação é uma nova (a do RetroAchievements ganha outra vez): vai para o topo.
        por_nas_recentes(&mut l, &e("repack:1:A", false, 0), "Jogo A", 950);
        assert_eq!(ver(&l), ["Jogo A 950 0", "Jogo B 200 0"]);
    }

    #[test]
    fn a_origem_vem_da_chave_de_cada_vigia() {
        let e = |key: &str, xbox: Option<u64>| crate::achievement_watch::Earned { key: key.into(), title: "T".into(), description: String::new(),
            icon_url: String::new(), xbox_title: xbox, xbox_account: String::new(), xbox_confirmed: false, gamerscore: 0 };
        let tabela = [("ra:123", None, "RetroAchievements"), ("ps3:NPWR1:2", None, "PlayStation 3"), ("x360:4D5307E6:1", None, "Xbox 360"),
            ("switch:Zelda:3", None, "Switch"), ("emu:C:\\x:1", None, "Emulador"), ("xbox:42:7", None, "Xbox"),
            ("steam:620:ACH", None, "Steam"), ("repack:620:ACH", Some(42), "Xbox"), ("repack:620:ACH", None, "Steam")];
        for (chave, xbox, esperada) in tabela {
            assert_eq!(origem(&e(chave, xbox)), esperada, "{chave}");
        }
    }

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

    /// O servidor de verdade, respondendo com uma biblioteca de mostra por 40 s, para
    /// testar de fora (curl, celular). Escreve o endereço com a chave no começo.
    #[test]
    #[ignore = "abre a porta 8370 na rede local"]
    fn servidor_de_mostra() {
        let s = Servidor::start().expect("porta ocupada");
        println!("ENDERECO {}", s.endereco);
        let fim = std::time::Instant::now() + Duration::from_secs(40);
        while std::time::Instant::now() < fim {
            while let Some((p, r)) = s.proximo() {
                let v = match p {
                    Pedido::Lista { aba, busca, desde, n } => serde_json::json!({
                        "total": 2, "ativos": 1, "aba": aba, "busca": busca, "desde": desde, "n": n,
                        "jogos": [
                            { "i": 0, "titulo": "Gears of War: E-Day", "fonte": "Xbox", "estado": "instalado", "pct": 0, "capa": "", "pode_baixar": false },
                            { "i": 1, "titulo": "Hollow Knight", "fonte": "Steam", "estado": "baixando", "pct": 42, "capa": "", "pode_baixar": false },
                        ]
                    }),
                    Pedido::Jogo { i } => serde_json::json!({ "i": i, "titulo": "Hollow Knight", "fonte": "Steam", "estado": "", "pct": 0, "capa": "", "pode_baixar": true }),
                    Pedido::Downloads => serde_json::json!({ "ativos": 1, "downloads": [{ "id": "18446744073709551615", "titulo": "Hollow Knight", "rotulo": "BAIXANDO", "tamanho": "4,2 de 9,0 GB", "percentual": "46,7%", "velocidade": "18,4 MB/s", "falta": "faltam 4 min", "motivo": "", "caminho": "direto", "fracao": 0.467, "cor": 0 }] }),
                    Pedido::Baixar { i, titulo, uri } => serde_json::json!({ "ok": true, "status": format!("{titulo} ({i}) pedido, uri={uri:?}") }),
                    Pedido::Download { id, cancelar } => serde_json::json!({ "ok": true, "id": id.to_string(), "cancelar": cancelar }),
                    Pedido::Jogar { titulo, .. } => serde_json::json!({ "ok": true, "status": format!("Abrindo {titulo} no PC") }),
                    Pedido::Agora => serde_json::json!({ "jogo": "Hollow Knight", "gravando": false, "ocupado": false, "mensagem": "" }),
                    Pedido::Capturar { gravar } => serde_json::json!({ "ok": true, "status": if gravar { "Gravando" } else { "Captura de tela feita" } }),
                };
                let _ = r.send(v);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn a_capa_fixa_da_steam_diz_o_numero() {
        assert_eq!(numero_da_capa_fixa("https://cdn.cloudflare.steamstatic.com/steam/apps/4115450/library_600x900.jpg"), 4115450);
        assert_eq!(numero_da_capa_fixa("https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/570/library_600x900.jpg"), 570);
        // A do caminho com hash já é a da loja; as de fora da Steam não têm número.
        assert_eq!(numero_da_capa_fixa("https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/4115450/471e7785/library_capsule.jpg"), 0);
        assert_eq!(numero_da_capa_fixa("https://images.launchbox-app.com/x/library_600x900.jpg"), 0);
        assert_eq!(numero_da_capa_fixa(""), 0);
    }

    /// Um GET ao servidor de teste com a chave no cookie, como a página faz; a resposta crua.
    fn pedir(porta: u16, chave: &str, caminho: &str) -> String {
        let mut c = TcpStream::connect(("127.0.0.1", porta)).unwrap();
        write!(c, "GET {caminho} HTTP/1.1\r\nHost: x\r\nCookie: t={chave}\r\n\r\n").unwrap();
        let mut r = String::new();
        let _ = std::io::Read::read_to_string(&mut c, &mut r);
        r
    }

    #[test]
    fn a_capa_da_loja_so_aceita_numero_e_quem_tem_a_chave() {
        const P: u16 = 18371;
        let s = Servidor::start_na(P).expect("porta de teste livre");
        let chave = s.endereco.rsplit_once("?t=").unwrap().1.to_string();
        for ruim in ["/capa-da-loja/", "/capa-da-loja/0", "/capa-da-loja/abc", "/capa-da-loja/..%2Fcelular.txt", "/capa-da-loja/99999999999"] {
            let r = pedir(P, &chave, ruim);
            assert!(r.starts_with("HTTP/1.1 404"), "{ruim}: {r}");
        }
        assert!(pedir(P, "errada", "/capa-da-loja/4115450").starts_with("HTTP/1.1 401"));
    }

    /// O celular mostrando o Phantom Blade Zero: `cargo test a_capa_do_jogo_novo_vem_da_loja -- --ignored`.
    #[test]
    #[ignore = "usa a rede"]
    fn a_capa_do_jogo_novo_vem_da_loja() {
        const P: u16 = 18372;
        let s = Servidor::start_na(P).expect("porta de teste livre");
        let chave = s.endereco.rsplit_once("?t=").unwrap().1.to_string();
        let r = pedir(P, &chave, "/capa-da-loja/4115450");
        println!("{r}");
        assert!(r.starts_with("HTTP/1.1 302"), "{r}");
        let destino = r.lines().find_map(|l| l.strip_prefix("Location: ")).expect("para onde ir");
        assert!(destino.contains("/store_item_assets/steam/apps/4115450/") && destino.ends_with("/library_capsule_2x.jpg"), "{destino}");
        // A segunda vez sai da memória, igual.
        assert!(pedir(P, &chave, "/capa-da-loja/4115450").contains(&format!("Location: {destino}\r\n")));
    }

    /// Desligar em Configurações > Celular fecha a porta na hora, e ligar de novo abre.
    #[test]
    fn desligar_fecha_a_porta() {
        const P: u16 = 18370;
        let s = Servidor::start_na(P).expect("porta de teste livre");
        assert!(TcpListener::bind(("0.0.0.0", P)).is_err(), "ligado: a porta é dele");
        drop(s);
        let livre = (0..50).any(|_| { std::thread::sleep(std::time::Duration::from_millis(20)); TcpListener::bind(("0.0.0.0", P)).is_ok() });
        assert!(livre, "desligado: a porta tem de soltar");
        assert!(Servidor::start_na(P).is_some(), "ligar de novo abre");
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
