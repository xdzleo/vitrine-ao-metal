//! O AVISO DO FIREWALL RESPONDIDO PELO CONTROLE: A permite, B recusa.
//!
//! DESLIGADO DE FÁBRICA: nada aparece, nem o aviso do Windows nem o cartão, e o programa novo
//! fica bloqueado para conexões que vêm de fora. "avisos_firewall=1" em `preferencias.txt`
//! religa a pergunta. Só `assumir_avisos` roda sempre. O resto vale com ela ligada.
//!
//! Na primeira vez que um programa abre uma porta (um jogo com multijogador, um servidor
//! de mídia), o Windows pergunta "Permitir que redes públicas e privadas acessem este
//! app?". Num console ninguém tem mouse para clicar, e o aviso ficava na tela, escurecendo
//! tudo, até alguém levantar do sofá.
//!
//! O DIÁLOGO NÃO SE DEIXA CLICAR. No Windows 11 ele é desenhado pelo próprio sistema numa
//! camada acima das janelas: o processo dele (`PickerHost.exe FirewallNotificationDialogServer`)
//! só tem uma janela "procuração" de tamanho zero (`Shell_SystemDialogProxy`), a automação
//! de interface não acha botão nenhum, e um WM_CLOSE nela é ignorado. Medido: a busca pelo
//! ponto do botão "Allow" devolve a janela que está ATRÁS do aviso.
//!
//! ENTÃO A RESPOSTA VAI DIRETO NA REGRA, que é o que o botão do Windows faz:
//! * Ao abrir o aviso, o Windows já cria duas regras de entrada BLOQUEANDO o programa
//!   (TCP e UDP, com a identificação "Query User{…}caminho"), e o registro do Firewall
//!   anota as duas (evento 2097, feitas pelo serviço do Firewall). É assim que se sabe de
//!   qual programa é o aviso: a regra criada no mesmo instante em que o `PickerHost` nasceu.
//! * "Permitir" (A): as duas regras viram "permitir" (`netsh … new action=allow`) e o
//!   `PickerHost` daquele aviso é encerrado, o que tira o diálogo da tela. Conferido contra
//!   o botão do Windows: o resultado é igual (mesma ação, mesmo perfil de rede).
//! * "Recusar" (B): só encerra o `PickerHost`. As regras de bloqueio ficam, igual ao
//!   "Cancelar" do Windows.
//!
//! Vários avisos ficam em fila: o Windows mostra um por vez, o mais antigo primeiro, e o
//! cartão segue a mesma ordem.
//!
//! O A NÃO PODE SAIR SEM QUERER. O aviso aparece no meio do jogo, e o A é o pulo de
//! quase todo jogo: um aperto que já vinha vindo liberaria a rede para um programa sem a
//! pessoa ler o nome. Os botões só valem `ARMAR` depois de o cartão aparecer (antes disso
//! são engolidos), e enquanto há aviso o mouse do controle fica parado (ver `PENDENTE`).
//!
//! O AVISO DO WINDOWS NEM APARECE (o objetivo é um console puro, sem teclado nem mouse).
//! Enquanto o Tungsten roda, a opção do Windows "notificar quando o Firewall bloquear um
//! app novo" fica desligada (`assumir_avisos`), e o Windows bloqueia em silêncio, sem
//! janela. Quem pergunta é o Tungsten: uma vigia lê, de segundo em segundo, os programas
//! que esperam conexão na rede (TCP escutando, UDP numa porta fixa, fora do próprio PC);
//! o que não tem regra nenhuma no Firewall vira o cartão, e A ou B cria a regra
//! (permitir ou bloquear, redes públicas e privadas, como o botão do Windows). Ao fechar,
//! o aviso do Windows volta como estava (`devolver_avisos`): sem o Tungsten na tela, um
//! programa novo não pode ficar bloqueado sem ninguém perguntar. O estado de antes fica
//! num arquivo, então nem uma queda do Tungsten perde o que era.
//!
//! O diálogo do Windows continua tratado (acima) para quando ele aparecer mesmo assim:
//! o Tungsten sem administrador, ou a opção religada por fora.
//!
//! Mudar regra do Firewall pede administrador: o Tungsten normalmente já roda elevado (ver
//! `elevacao`). Sem isso o `netsh` recusa, o aviso fica na tela e o cartão diz o motivo.

use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, BOOL, FILETIME, HWND, LPARAM};
use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, GetWindowThreadProcessId};

use crate::{
    controller_glyphs::Button,
    layout::{Fonts, Quad, QuadList, UiState},
    text::Atlas,
    theme::{alpha, rgb},
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Há um aviso do Firewall na tela: o mouse do controle não age (o A dele é um clique).
pub static PENDENTE: AtomicBool = AtomicBool::new(false);

/// Quanto o cartão espera antes de aceitar A ou B.
pub const ARMAR: Duration = Duration::from_millis(1000);
/// Quanto o resultado ("Rede liberada") fica no cartão depois da resposta.
const RESULTADO: Duration = Duration::from_millis(1600);
/// A regra e o `PickerHost` nascem no mesmo instante (medido: menos de meio segundo).
/// A folga é curta de propósito: com 10 s, o segundo aviso de uma sequência ficou com a
/// regra do primeiro (a dele ainda não estava no registro), e o A teria liberado o
/// programa errado.
const FOLGA_S: f64 = 3.0;

/// Um aviso do Firewall esperando resposta.
#[derive(Clone, Debug, PartialEq)]
pub struct Pedido {
    /// O `PickerHost` deste aviso: encerrá-lo tira o diálogo da tela.
    pub pid: u32,
    /// Quando o aviso nasceu (segundos desde 1970, UTC): a ordem da fila.
    pub criado: f64,
    /// O programa que pediu a rede, e o nome da regra que o Windows criou para ele.
    pub caminho: String,
    pub regra: String,
    /// `true`: veio do diálogo do Windows (`pid` é o `PickerHost`). `false`: o Tungsten
    /// achou o programa escutando sem regra (`pid` é o do programa), e o Windows não abriu nada.
    pub dialogo: bool,
}

impl Pedido {
    /// O nome que o cartão mostra: o arquivo, sem o ".exe".
    pub fn nome(&self) -> String {
        let arquivo = self.caminho.rsplit(['\\', '/']).next().unwrap_or("");
        let nome = arquivo.strip_suffix(".exe").or_else(|| arquivo.strip_suffix(".EXE")).unwrap_or(arquivo);
        if nome.is_empty() { self.regra.clone() } else { nome.to_string() }
    }

    /// A pasta do programa, que quase sempre é o nome do jogo ("…\Phantom Blade Zero\pbz.exe").
    /// Pastas genéricas ("bin", "Win64", "Binaries") não dizem nada: sobe-se até uma que diga.
    pub fn pasta(&self) -> String {
        const GENERICAS: [&str; 12] = ["bin", "bin64", "binaries", "win64", "win32", "x64", "x86", "release", "steam", "platform", "game", "app"];
        let mut partes: Vec<&str> = self.caminho.split(['\\', '/']).filter(|p| !p.is_empty()).collect();
        partes.pop();
        while let Some(p) = partes.pop() {
            if !GENERICAS.contains(&p.to_ascii_lowercase().as_str()) && !p.ends_with(':') {
                return p.to_string();
            }
        }
        String::new()
    }
}

/// O que aconteceu com uma resposta.
#[derive(Clone, Debug, PartialEq)]
pub enum Resposta {
    Feita { pid: u32, permitiu: bool },
    Falhou { pid: u32, motivo: String },
}

/* ---------------- A leitura (pura, para testar) ---------------- */

/// O valor de um `<Data Name='…'>` de um evento em XML, sem os escapes.
fn campo(evento: &str, nome: &str) -> Option<String> {
    let abre = format!("<Data Name='{nome}'>");
    let de = evento.find(&abre)? + abre.len();
    let ate = evento[de..].find("</Data>")? + de;
    Some(evento[de..ate].replace("&apos;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"))
}

/// "2026-12-17T01:45:55.4020737Z" em segundos desde 1970.
fn instante(iso: &str) -> Option<f64> {
    let n = |a: usize, b: usize| iso.get(a..b)?.parse::<i64>().ok();
    let (ano, mes, dia) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let (h, m) = (n(11, 13)?, n(14, 16)?);
    let seg: f64 = iso.get(17..)?.trim_end_matches('Z').parse().ok()?;
    // Dias desde 1970 (o algoritmo de Howard Hinnant).
    let a = if mes <= 2 { ano - 1 } else { ano };
    let era = a.div_euclid(400);
    let ano_era = a - era * 400;
    let dia_ano = (153 * (if mes > 2 { mes - 3 } else { mes + 9 }) + 2) / 5 + dia - 1;
    let dia_era = ano_era * 365 + ano_era / 4 - ano_era / 100 + dia_ano;
    let dias = era * 146_097 + dia_era - 719_468;
    Some((dias * 86_400 + h * 3_600 + m * 60) as f64 + seg)
}

/// Uma regra "perguntar ao usuário" criada BLOQUEANDO pelo serviço do Firewall: a marca
/// de um aviso aberto. (instante, caminho, nome da regra)
fn regras_de_aviso(xml: &str) -> Vec<(f64, String, String)> {
    xml.split("<Event ")
        .filter_map(|evento| {
            let id = campo(evento, "RuleId")?;
            let pelo_servico = campo(evento, "ModifyingApplication")?.to_ascii_lowercase().ends_with("\\svchost.exe");
            if !id.contains("Query User{") || campo(evento, "Action")? != "2" || campo(evento, "Direction")? != "1" || !pelo_servico {
                return None;
            }
            let de = evento.find("SystemTime='")? + "SystemTime='".len();
            let quando = instante(&evento[de..de + evento[de..].find('\'')?])?;
            Some((quando, campo(evento, "ApplicationPath")?, campo(evento, "RuleName")?))
        })
        .filter(|(_, caminho, regra)| !caminho.is_empty() && !regra.is_empty())
        .collect()
}

/// A regra mais perto do nascimento do aviso, se perto o bastante e ainda sem dono.
/// `usadas`: as regras que já viraram par de outro aviso (caminho e instante); uma regra
/// nunca serve a dois avisos. Sem par: o aviso espera o registro alcançar.
fn par_do_aviso(criado: f64, regras: &[(f64, String, String)], usadas: &[(String, f64)]) -> Option<(f64, String, String)> {
    regras
        .iter()
        .filter(|(quando, caminho, _)| !usadas.iter().any(|(c, q)| c == caminho && (q - quando).abs() < 0.5))
        .filter(|(quando, ..)| (quando - criado).abs() <= FOLGA_S)
        .min_by(|a, b| (a.0 - criado).abs().total_cmp(&(b.0 - criado).abs()))
        .cloned()
}

/* ---------------- O Windows ---------------- */

/// A classe da janela "procuração" dos diálogos que o próprio Windows desenha (o do
/// Firewall entre eles). Tem tamanho zero e não recebe clique: o assistente não a apresenta.
pub const PROCURACAO: &str = "Shell_SystemDialogProxy";
pub fn procuracao(classe: &str) -> bool {
    classe == PROCURACAO
}

/// Os `PickerHost` com uma procuração de diálogo do sistema aberta.
unsafe fn dialogos() -> Vec<u32> {
    unsafe extern "system" fn cada(hwnd: HWND, dados: LPARAM) -> BOOL {
        let lista = &mut *(dados.0 as *mut Vec<u32>);
        let mut nome = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut nome).max(0) as usize;
        if procuracao(&String::from_utf16_lossy(&nome[..n])) {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid != 0 && !lista.contains(&pid) && crate::aviso::exe_de(pid) == "pickerhost.exe" {
                lista.push(pid);
            }
        }
        BOOL(1)
    }
    let mut lista: Vec<u32> = Vec::new();
    let _ = EnumWindows(Some(cada), LPARAM(&mut lista as *mut _ as isize));
    lista
}

/// Quando o processo nasceu, em segundos desde 1970 (UTC).
unsafe fn nascimento(pid: u32) -> Option<f64> {
    let processo = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let (mut criado, mut saida, mut nucleo, mut usuario) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    let ok = GetProcessTimes(processo, &mut criado, &mut saida, &mut nucleo, &mut usuario).is_ok();
    let _ = CloseHandle(processo);
    ok.then(|| {
        let ticks = ((criado.dwHighDateTime as u64) << 32) | criado.dwLowDateTime as u64;
        (ticks as f64 - 116_444_736_000_000_000.0) / 10_000_000.0
    })
}

/// As regras de aviso dos últimos dez minutos, do registro do Firewall.
fn regras_recentes() -> Vec<(f64, String, String)> {
    let saida = std::process::Command::new("wevtutil")
        .args([
            "qe",
            "Microsoft-Windows-Windows Firewall With Advanced Security/Firewall",
            "/q:*[System[(EventID=2097) and TimeCreated[timediff(@SystemTime) <= 600000]]]",
            "/f:xml",
            "/rd:true",
            "/c:60",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match saida {
        Ok(s) if s.status.success() => regras_de_aviso(&String::from_utf8_lossy(&s.stdout)),
        _ => Vec::new(),
    }
}

/// Encerra o `PickerHost` do aviso, conferindo que o número ainda é dele.
unsafe fn tirar_da_tela(pid: u32) -> bool {
    if crate::aviso::exe_de(pid) != "pickerhost.exe" {
        return true; // Já saiu (a pessoa respondeu com o mouse).
    }
    let Ok(processo) = OpenProcess(PROCESS_TERMINATE, false, pid) else { return false };
    let ok = TerminateProcess(processo, 1).is_ok();
    let _ = CloseHandle(processo);
    ok
}

/// As duas regras do aviso (TCP e UDP) passam a permitir.
fn permitir(p: &Pedido) -> Result<(), String> {
    let saida = std::process::Command::new("netsh")
        .args(["advfirewall", "firewall", "set", "rule"])
        .raw_arg(format!("name=\"{}\"", p.regra))
        .arg("dir=in")
        .raw_arg(format!("program=\"{}\"", p.caminho))
        .args(["new", "action=allow"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("netsh não abriu: {e}"))?;
    if saida.status.success() {
        return Ok(());
    }
    let texto = String::from_utf8_lossy(&saida.stdout).to_ascii_lowercase();
    Err(if texto.contains("elevation") || texto.contains("elevação") || !crate::elevacao::elevado() {
        "Precisa do Matrix como administrador".into()
    } else {
        "O Windows recusou a mudança".into()
    })
}

/// Cria a regra de entrada do programa (sem o diálogo do Windows): permitir ou bloquear,
/// qualquer protocolo, redes privadas e públicas, como o botão do Windows faz.
fn criar_regra(p: &Pedido, permitir: bool) -> Result<(), String> {
    let saida = std::process::Command::new("netsh")
        .args(["advfirewall", "firewall", "add", "rule"])
        .raw_arg(format!("name=\"{}\"", p.regra))
        .args(["dir=in", if permitir { "action=allow" } else { "action=block" }])
        .raw_arg(format!("program=\"{}\"", p.caminho))
        .args(["enable=yes", "profile=private,public"])
        .raw_arg("description=\"Respondido pelo controle no Matrix\"")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("netsh não abriu: {e}"))?;
    if saida.status.success() {
        Ok(())
    } else if !crate::elevacao::elevado() {
        Err("Precisa do Matrix como administrador".into())
    } else {
        Err("O Windows recusou a regra".into())
    }
}

/// Uma porta aberta para a rede: (pid, porta, só no próprio PC?, é TCP?).
type Escuta = (u32, u16, bool, bool);

/// Lê as tabelas cruas do Windows (IPv4 e IPv6, TCP escutando e UDP). Pura sobre bytes.
fn linhas_de_tabela(buf: &[u8], tamanho_linha: usize, endereco: usize, porta: usize, pid: usize, v6: bool, tcp: bool) -> Vec<Escuta> {
    let le = |i: usize| buf.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let Some(n) = le(0) else { return Vec::new() };
    (0..n as usize)
        .filter_map(|k| {
            let base = 4 + k * tamanho_linha;
            let linha = buf.get(base..base + tamanho_linha)?;
            let local = if v6 {
                linha[endereco..endereco + 15].iter().all(|&b| b == 0) && linha[endereco + 15] == 1
            } else {
                linha[endereco] == 127
            };
            let porta = u16::from_be_bytes([linha[porta], linha[porta + 1]]);
            Some((le(base + pid)?, porta, local, tcp))
        })
        .collect()
}

unsafe fn escutas_de_rede() -> Vec<Escuta> {
    use windows::Win32::NetworkManagement::IpHelper::{GetExtendedTcpTable, GetExtendedUdpTable, TCP_TABLE_OWNER_PID_LISTENER, UDP_TABLE_OWNER_PID};
    let mut todas = Vec::new();
    // (familia, tcp, tamanho da linha, onde ficam o endereço, a porta e o pid)
    for (familia, tcp, linha, end, porta, pid) in [(2u32, true, 24, 4, 8, 20), (23, true, 56, 0, 20, 52), (2, false, 12, 0, 4, 8), (23, false, 28, 0, 20, 24)] {
        let mut tamanho = 0u32;
        let ler = |buf: Option<*mut core::ffi::c_void>, t: &mut u32| if tcp {
            GetExtendedTcpTable(buf, t, false, familia, TCP_TABLE_OWNER_PID_LISTENER, 0)
        } else {
            GetExtendedUdpTable(buf, t, false, familia, UDP_TABLE_OWNER_PID, 0)
        };
        let _ = ler(None, &mut tamanho);
        let mut buf = vec![0u8; tamanho as usize + 4096];
        let mut t = buf.len() as u32;
        if ler(Some(buf.as_mut_ptr().cast()), &mut t) == 0 {
            todas.extend(linhas_de_tabela(&buf, linha, end, porta, pid, familia == 23, tcp));
        }
    }
    todas
}

/// A porta é da conta do Firewall? TCP escutando fora do próprio PC sempre; UDP só numa
/// porta fixa (as do sistema ficam de fora: o mDNS e a descoberta de aparelhos, que todo
/// navegador abre, e o intervalo de portas que o Windows sorteia para quem só conversa).
pub fn porta_conta(e: &Escuta) -> bool {
    let (_, porta, local, tcp) = *e;
    if local || porta == 0 {
        return false;
    }
    tcp || (porta < 49152 && ![5353, 5355, 1900, 3702, 137, 138].contains(&porta))
}

/// O caminho inteiro do programa.
unsafe fn caminho_de(pid: u32) -> Option<String> {
    use windows::Win32::System::Threading::{QueryFullProcessImageNameW, PROCESS_NAME_WIN32};
    let processo = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut caminho = [0u16; 1024];
    let mut n = caminho.len() as u32;
    let ok = QueryFullProcessImageNameW(processo, PROCESS_NAME_WIN32, windows::core::PWSTR(caminho.as_mut_ptr()), &mut n).is_ok();
    let _ = CloseHandle(processo);
    ok.then(|| String::from_utf16_lossy(&caminho[..n as usize]))
}

#[link(name = "kernel32")]
extern "system" {
    fn ProcessIdToSessionId(pid: u32, sessao: *mut u32) -> i32;
}

/// A sessão do processo (0: os serviços do Windows; `None`: sem acesso).
fn sessao_de(pid: u32) -> Option<u32> {
    let mut sessao = 0u32;
    (unsafe { ProcessIdToSessionId(pid, &mut sessao) } != 0).then_some(sessao)
}

/// Os programas de fora do Windows esperando conexão: (pid, caminho em minúsculas, caminho).
///
/// SÓ OS DA SESSÃO DE QUEM ESTÁ NO PC. O Windows nunca pergunta por um serviço (que roda
/// na sessão 0, sem tela): achado no teste real, o serviço do aquasuite escutava sem regra
/// e virava cartão a cada abertura do Tungsten.
unsafe fn programas_escutando() -> Vec<(u32, String, String)> {
    let nosso = std::process::id();
    let minha_sessao = sessao_de(nosso);
    let sistema = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()).to_lowercase() + "\\";
    let mut vistos: Vec<(u32, String, String)> = Vec::new();
    for e in escutas_de_rede().into_iter().filter(porta_conta) {
        let pid = e.0;
        if pid <= 4 || pid == nosso || vistos.iter().any(|v| v.0 == pid) || minha_sessao.is_none() || sessao_de(pid) != minha_sessao {
            continue;
        }
        let Some(caminho) = caminho_de(pid) else { continue };
        let chave = caminho.to_lowercase();
        if chave.starts_with(&sistema) || vistos.iter().any(|v| v.1 == chave) {
            continue;
        }
        vistos.push((pid, chave, caminho));
    }
    vistos
}

/// `%ProgramFiles%\x` como o Windows guarda, com as variáveis trocadas, em minúsculas.
fn expandir(caminho: &str) -> String {
    let mut saida = String::new();
    let mut resto = caminho;
    while let Some(i) = resto.find('%') {
        saida.push_str(&resto[..i]);
        let depois = &resto[i + 1..];
        match depois.find('%') {
            Some(j) => {
                let nome = &depois[..j];
                saida.push_str(&std::env::var(nome).unwrap_or_else(|_| format!("%{nome}%")));
                resto = &depois[j + 1..];
            }
            None => {
                saida.push('%');
                resto = depois;
            }
        }
    }
    saida.push_str(resto);
    saida.to_lowercase()
}

/// Os programas que já têm alguma regra no Firewall (de qualquer tipo): o Windows não
/// perguntaria por eles, e o Tungsten também não.
fn programas_com_regra() -> Option<std::collections::HashSet<String>> {
    let saida = std::process::Command::new("powershell")
        // Em UTF-8: na página do console (850 em português) o caminho com acento
        // (`C:\Users\João\...`) chegava estragado, e o programa com regra parecia sem regra.
        .args(["-NoProfile", "-NonInteractive", "-Command", "[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false; Get-NetFirewallApplicationFilter | ForEach-Object { $_.Program }"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    saida.status.success().then(|| String::from_utf8_lossy(&saida.stdout).lines().map(|l| expandir(l.trim())).filter(|l| !l.is_empty()).collect())
}

/* ---------------- O aviso do Windows, desligado enquanto o Tungsten roda ---------------- */

fn arquivo_antes() -> Option<std::path::PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| std::path::Path::new(&d).join("Vitrine").join("firewall-avisos-antes.txt"))
}

fn netsh_aviso(perfil: &str, ligado: bool) -> bool {
    std::process::Command::new("netsh")
        .args(["advfirewall", "set", perfil, "settings", "inboundusernotification", if ligado { "enable" } else { "disable" }])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|s| s.status.success())
}

/// Desliga o aviso do Windows, guardando antes como cada perfil estava (se já não está
/// guardado: depois de uma queda, o arquivo de antes é o que vale). Só elevado: sem
/// administrador o Tungsten não consegue responder, e o aviso do Windows tem que ficar.
pub fn assumir_avisos() -> bool {
    let Some(arquivo) = arquivo_antes() else { return false };
    if !crate::elevacao::elevado() {
        return false;
    }
    if !arquivo.is_file() {
        let lido = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", "Get-NetFirewallProfile | ForEach-Object { \"$($_.Name)=$($_.NotifyOnListen)\" }"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        let Ok(lido) = lido else { return false };
        let texto = String::from_utf8_lossy(&lido.stdout).to_string();
        if !lido.status.success() || !texto.contains('=') {
            return false;
        }
        if let Some(pasta) = arquivo.parent() {
            let _ = std::fs::create_dir_all(pasta);
        }
        if std::fs::write(&arquivo, texto).is_err() {
            return false;
        }
    }
    netsh_aviso("allprofiles", false)
}

/// Devolve o aviso do Windows como estava antes de o Tungsten assumir.
pub fn devolver_avisos() {
    let Some(arquivo) = arquivo_antes() else { return };
    let Ok(texto) = std::fs::read_to_string(&arquivo) else { return };
    let mut tudo_certo = true;
    for linha in texto.lines() {
        let Some((nome, valor)) = linha.trim().split_once('=') else { continue };
        let perfil = match nome.trim().to_ascii_lowercase().as_str() {
            "domain" => "domainprofile",
            "private" => "privateprofile",
            "public" => "publicprofile",
            _ => continue,
        };
        // "NotConfigured" é o padrão do Windows, que é avisar.
        tudo_certo &= netsh_aviso(perfil, !valor.trim().eq_ignore_ascii_case("false"));
    }
    if tudo_certo {
        let _ = std::fs::remove_file(&arquivo);
    }
}

/* ---------------- O serviço ---------------- */

pub struct Servico {
    pedidos: Arc<Mutex<Vec<Pedido>>>,
    /// Programas que o cartão já respondeu (em minúsculas): não voltam antes de a lista de
    /// regras ser relida.
    decididos: Arc<Mutex<std::collections::HashSet<String>>>,
    tx: mpsc::Sender<Resposta>,
    rx: mpsc::Receiver<Resposta>,
}

impl Servico {
    /// Uma vigia de fundo olha a cada 300 ms; o registro só é lido quando nasce um aviso.
    pub fn start() -> Self {
        let pedidos: Arc<Mutex<Vec<Pedido>>> = Arc::default();
        let decididos: Arc<Mutex<std::collections::HashSet<String>>> = Arc::default();
        let vigia = pedidos.clone();
        let decididos_vigia = decididos.clone();
        let _ = std::thread::Builder::new().name("vitrine-firewall".into()).spawn(move || {
            // Os `PickerHost` que não são do Firewall (outro diálogo do sistema), ou cuja
            // regra não apareceu em 15 s: não se pergunta de novo.
            let mut outros: Vec<u32> = Vec::new();
            let mut tentando: Vec<(u32, f64, Instant)> = Vec::new();
            let mut usadas: Vec<(String, f64)> = Vec::new();
            // Os programas escutando: as regras conhecidas, quando foram lidas, e desde
            // quando cada programa sem regra foi visto (o cartão só sai depois de uma
            // leitura das regras posterior a isso).
            let mut com_regra: std::collections::HashSet<String> = Default::default();
            let mut lidas: Option<Instant> = None;
            let mut sem_regra_desde: std::collections::HashMap<String, Instant> = Default::default();
            let mut volta = 0u64;
            loop {
                volta += 1;
                let vivos = unsafe { dialogos() };
                outros.retain(|p| vivos.contains(p));
                tentando.retain(|(p, ..)| vivos.contains(p));
                let mut lista = vigia.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let antes = lista.len();
                lista.retain(|p| !p.dialogo || vivos.contains(&p.pid));
                let mut mudou = lista.len() != antes;
                if volta % 3 == 1 {
                    let decididos = decididos_vigia.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    let escutando = unsafe { programas_escutando() };
                    let novos: Vec<&(u32, String, String)> = escutando.iter().filter(|(_, chave, _)| !com_regra.contains(chave) && !decididos.contains(chave)).collect();
                    sem_regra_desde.retain(|c, _| novos.iter().any(|n| &n.1 == c));
                    for n in &novos {
                        sem_regra_desde.entry(n.1.clone()).or_insert_with(Instant::now);
                    }
                    /* Reler as regras abre um PowerShell (meio segundo de processador). Com todos
                     * os programas já no cartão, esperando a pessoa (às vezes no meio do jogo),
                     * a releitura só serve para notar regra feita por fora: a cada 30 s basta.
                     * Antes ela ia a cada 2 s enquanto o cartão estivesse na tela. */
                    let ja_perguntados = novos.iter().all(|n| lista.iter().any(|p| p.caminho.to_lowercase() == n.1));
                    let intervalo = Duration::from_secs(if ja_perguntados { 30 } else { 2 });
                    if !novos.is_empty() && lidas.is_none_or(|t| t.elapsed() > intervalo) {
                        if let Some(regras) = programas_com_regra() {
                            com_regra = regras;
                            lidas = Some(Instant::now());
                        }
                    }
                    // Sai da fila o que parou de escutar, ganhou regra ou já foi respondido.
                    let antes = lista.len();
                    lista.retain(|p| p.dialogo || novos.iter().any(|n| n.2 == p.caminho && !com_regra.contains(&n.1)));
                    mudou |= lista.len() != antes;
                    for (pid, chave, caminho) in novos {
                        let visto = sem_regra_desde.get(chave).copied();
                        let depois_da_leitura = lidas.zip(visto).is_some_and(|(l, v)| l > v);
                        if com_regra.contains(chave) || !depois_da_leitura || lista.iter().any(|p| p.caminho.to_lowercase() == *chave) {
                            continue;
                        }
                        let regra = caminho.rsplit(['\\', '/']).next().unwrap_or(caminho).to_string();
                        eprintln!("aviso do firewall: {caminho} escutando sem regra (o Windows nao perguntou)");
                        let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
                        lista.push(Pedido { pid: *pid, criado: agora, caminho: caminho.clone(), regra, dialogo: false });
                        mudou = true;
                    }
                }
                for &pid in &vivos {
                    if outros.contains(&pid) || lista.iter().any(|p| p.pid == pid) || tentando.iter().any(|t| t.0 == pid) {
                        continue;
                    }
                    match unsafe { nascimento(pid) } {
                        Some(criado) => tentando.push((pid, criado, Instant::now())),
                        None => outros.push(pid),
                    }
                }
                if !tentando.is_empty() {
                    let regras = regras_recentes();
                    tentando.retain(|&(pid, criado, desde)| {
                        if let Some((quando, caminho, regra)) = par_do_aviso(criado, &regras, &usadas) {
                            eprintln!("aviso do firewall: {caminho} (regra {:+.2} s do aviso)", quando - criado);
                            usadas.push((caminho.clone(), quando));
                            if usadas.len() > 64 { usadas.remove(0); }
                            lista.push(Pedido { pid, criado, caminho, regra, dialogo: true });
                            mudou = true;
                            false
                        } else if desde.elapsed() > Duration::from_secs(15) {
                            outros.push(pid);
                            false
                        } else {
                            true
                        }
                    });
                }
                if mudou {
                    lista.sort_by(|a, b| a.criado.total_cmp(&b.criado));
                    *vigia.lock().unwrap_or_else(|e| e.into_inner()) = lista;
                    crate::wake::notify();
                }
                // Com o jogo na frente, um segundo a mais na pergunta do Windows não faz falta.
                std::thread::sleep(Duration::from_millis(if crate::prioridade::jogo_a_vista() { 1000 } else { 300 }));
            }
        });
        let (tx, rx) = mpsc::channel();
        Self { pedidos, decididos, tx, rx }
    }

    /// O aviso que está na tela (o mais antigo da fila).
    #[cfg(test)]
    fn todos(&self) -> Vec<Pedido> {
        self.pedidos.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn atual(&self) -> Option<Pedido> {
        self.pedidos.lock().unwrap_or_else(|e| e.into_inner()).first().cloned()
    }

    /// Responde fora do quadro (o `netsh` leva uns 100 ms).
    pub fn responder(&self, pedido: &Pedido, sim: bool) {
        let (p, tx, pedidos, decididos) = (pedido.clone(), self.tx.clone(), self.pedidos.clone(), self.decididos.clone());
        let _ = std::thread::Builder::new().name("vitrine-firewall-resposta".into()).spawn(move || {
            if !p.dialogo {
                // Sem diálogo do Windows: a resposta é a própria regra.
                match criar_regra(&p, sim) {
                    Ok(()) => {
                        decididos.lock().unwrap_or_else(|e| e.into_inner()).insert(p.caminho.to_lowercase());
                        let _ = tx.send(Resposta::Feita { pid: p.pid, permitiu: sim });
                        pedidos.lock().unwrap_or_else(|e| e.into_inner()).retain(|x| x.pid != p.pid || x.dialogo);
                    }
                    Err(motivo) => {
                        let _ = tx.send(Resposta::Falhou { pid: p.pid, motivo });
                    }
                }
                crate::wake::notify();
                return;
            }
            if sim {
                if let Err(motivo) = permitir(&p) {
                    let _ = tx.send(Resposta::Falhou { pid: p.pid, motivo });
                    crate::wake::notify();
                    return;
                }
            }
            if unsafe { tirar_da_tela(p.pid) } {
                // O resultado antes de sair da fila: ao contrário, o laço podia ver a fila
                // vazia primeiro e esconder o cartão sem o "Rede liberada".
                let _ = tx.send(Resposta::Feita { pid: p.pid, permitiu: sim });
                pedidos.lock().unwrap_or_else(|e| e.into_inner()).retain(|x| x.pid != p.pid || !x.dialogo);
            } else {
                let motivo = if sim { "Rede liberada; o aviso não fechou" } else { "O aviso não fechou" };
                let _ = tx.send(Resposta::Falhou { pid: p.pid, motivo: motivo.into() });
            }
            crate::wake::notify();
        });
    }

    pub fn resposta(&self) -> Option<Resposta> {
        self.rx.try_recv().ok()
    }
}

/* ---------------- O cartão ---------------- */

/// O que o cartão mostra neste quadro.
#[derive(Clone, Debug, PartialEq)]
pub enum Estado {
    /// Esperando resposta; `pronto` de 0 a 1 enquanto os botões armam.
    Pergunta { pedido: Pedido, pronto: f32 },
    Respondendo { pedido: Pedido, permitir: bool },
    Feito { pedido: Pedido, permitiu: bool },
    Erro { pedido: Pedido, motivo: String },
}

impl Estado {
    fn pedido(&self) -> &Pedido {
        match self {
            Estado::Pergunta { pedido, .. } | Estado::Respondendo { pedido, .. } | Estado::Feito { pedido, .. } | Estado::Erro { pedido, .. } => pedido,
        }
    }
}

/// O que o laço guarda entre quadros: o aviso à vista, desde quando, e a resposta.
#[derive(Default)]
pub struct Controle {
    visto: Option<(Pedido, Instant)>,
    respondendo: Option<(u32, bool)>,
    fim: Option<(Estado, Instant)>,
}

impl Controle {
    /// Acompanha a fila; devolve `true` quando um aviso novo chega (para o som).
    pub fn acompanhar(&mut self, servico: &Servico) -> bool {
        let mut novo = false;
        while let Some(r) = servico.resposta() {
            let pedido = self.visto.as_ref().map(|v| v.0.clone()).filter(|p| match &r { Resposta::Feita { pid, .. } | Resposta::Falhou { pid, .. } => p.pid == *pid });
            if let Some(pedido) = pedido {
                let estado = match r {
                    Resposta::Feita { permitiu, .. } => Estado::Feito { pedido, permitiu },
                    Resposta::Falhou { motivo, .. } => Estado::Erro { pedido, motivo },
                };
                self.fim = Some((estado, Instant::now()));
            }
            self.respondendo = None;
        }
        let atual = servico.atual();
        match (&atual, &self.visto) {
            (Some(a), Some((v, _))) if a.pid == v.pid => {}
            (Some(a), _) => {
                // O de antes saiu (respondido aqui ou com o mouse); o resultado ainda aparece.
                novo = true;
                self.visto = Some((a.clone(), Instant::now()));
                self.fim = None;
            }
            (None, _) => self.visto = None,
        }
        if self.fim.as_ref().is_some_and(|(_, quando)| quando.elapsed() > RESULTADO) {
            self.fim = None;
        }
        PENDENTE.store(self.visto.is_some(), Ordering::Release);
        novo
    }

    /// O botão é do aviso? `true`: o evento foi usado (ou engolido antes de armar).
    pub fn botao(&mut self, servico: &Servico, kind: crate::input::Kind) -> bool {
        let Some((pedido, desde)) = self.visto.as_ref() else { return false };
        let sim = match kind {
            crate::input::Kind::Accept => true,
            crate::input::Kind::Back => false,
            _ => return false,
        };
        if desde.elapsed() >= ARMAR && self.respondendo.is_none() {
            self.respondendo = Some((pedido.pid, sim));
            servico.responder(pedido, sim);
        }
        true
    }

    pub fn estado(&self) -> Option<Estado> {
        if let Some((e, _)) = &self.fim {
            // Um erro com o aviso ainda na tela: a pergunta volta a valer depois de lido.
            return Some(e.clone());
        }
        let (pedido, desde) = self.visto.as_ref()?;
        Some(match self.respondendo {
            Some((pid, permitir)) if pid == pedido.pid => Estado::Respondendo { pedido: pedido.clone(), permitir },
            _ => Estado::Pergunta { pedido: pedido.clone(), pronto: (desde.elapsed().as_secs_f32() / ARMAR.as_secs_f32()).min(1.0) },
        })
    }

    pub fn ativo(&self) -> bool {
        self.visto.is_some() || self.fim.is_some()
    }
}

/// O tamanho do cartão, em pixels de 1080p.
pub const LARGURA: f32 = 460.0;
pub const ALTURA: f32 = 212.0;
const QUADS: usize = 1536;

pub struct Cartao {
    camada: crate::camada::Camada,
    scale: f32,
    mostrado: Option<Estado>,
    quadro: Instant,
}

impl Cartao {
    pub unsafe fn new(
        device: &windows::Win32::Graphics::Direct3D12::ID3D12Device,
        queue: &windows::Win32::Graphics::Direct3D12::ID3D12CommandQueue,
        pipeline: &windows::Win32::Graphics::Direct3D12::ID3D12PipelineState,
        root: &windows::Win32::Graphics::Direct3D12::ID3D12RootSignature,
        heap: &windows::Win32::Graphics::Direct3D12::ID3D12DescriptorHeap,
        scale: f32,
    ) -> windows::core::Result<Self> {
        let camada = crate::camada::Camada::new(
            device, queue, pipeline, root, heap,
            windows::core::w!("Vitrine.AvisoFirewall"), windows::core::w!("Aviso do Firewall"),
            (LARGURA * scale).round() as u32, (ALTURA * scale).round() as u32, QUADS,
        )?;
        Ok(Self { camada, scale, mostrado: None, quadro: Instant::now() })
    }

    /// `estado` `None` esconde. Redesenha enquanto os botões armam, e quando muda.
    pub unsafe fn tick(&mut self, atlas: &Atlas, fonts: &Fonts, ui: &UiState, estado: Option<&Estado>) -> windows::core::Result<()> {
        let Some(estado) = estado else {
            if self.camada.visivel {
                self.camada.esconder();
            }
            self.mostrado = None;
            return Ok(());
        };
        let armando = matches!(estado, Estado::Pergunta { pronto, .. } if *pronto < 1.0);
        let mudou = self.mostrado.as_ref() != Some(estado);
        if !mudou && self.camada.visivel && !(armando && self.quadro.elapsed() >= Duration::from_millis(16)) && self.quadro.elapsed() < Duration::from_secs(2) {
            return Ok(());
        }
        let mut quads = vec![Quad::default(); QUADS];
        let mut list = QuadList::new(&mut quads);
        desenhar(&mut list, atlas, fonts, ui, estado, self.scale);
        let n = list.len();
        let (x, y) = self.camada.meio_direita((28.0 * self.scale) as i32);
        self.camada.mostrar(&quads[..n], x, y)?;
        // Um jogo "sempre por cima" pode passar à frente: reafirmar de vez em quando.
        self.camada.reafirmar();
        self.mostrado = Some(estado.clone());
        self.quadro = Instant::now();
        Ok(())
    }
}

/// O cartão: vidro escuro, o escudo, a pergunta, o programa e os dois botões.
pub fn desenhar(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, estado: &Estado, scale: f32) {
    let s = |v: f32| v * scale;
    let (w, h) = (s(LARGURA), s(ALTURA));
    let raio = s(22.0);
    let ambar = rgb(0xf2c94c);
    let verde = rgb(0x5ee38a);
    let vermelho = rgb(0xff7a6b);
    let branco = rgb(0xf4f5fa);
    let suave = alpha(rgb(0xffffff), 0.62);
    let cor = match estado {
        Estado::Feito { permitiu: true, .. } => verde,
        Estado::Feito { permitiu: false, .. } | Estado::Erro { .. } => vermelho,
        _ => ambar,
    };
    list.glass(0.0, 0.0, w, h, alpha(rgb(0x0b0c10), 0.86), alpha(rgb(0xffffff), 0.50), s(1.4), raio);
    list.glow(s(58.0), s(62.0), s(90.0), s(80.0), alpha(cor, 0.20));
    list.glass(s(3.0), s(3.0), w - s(6.0), h - s(6.0), alpha(rgb(0xffffff), 0.0), alpha(rgb(0xffffff), 0.18), s(1.0), raio - s(3.0));

    let bold = atlas.font(fonts.notification_bold);
    let body = atlas.font(fonts.notification);
    let em = |f: &crate::text::Font, px: f32| s(px) / f.px as f32;
    let esquerda = s(26.0);

    // O escudo: um selo redondo com a cor do momento e o "!" (ou o resultado).
    let (sx, sy, sd) = (esquerda, s(24.0), s(44.0));
    list.rect(sx, sy, sd, sd, alpha(cor, 0.20), sd * 0.5);
    list.rect(sx + s(2.0), sy + s(2.0), sd - s(4.0), sd - s(4.0), alpha(cor, 0.0), sd * 0.5);
    let marca = match estado {
        Estado::Feito { permitiu: true, .. } => "✓",
        Estado::Feito { permitiu: false, .. } => "×",
        _ => "!",
    };
    let marca_esc = em(bold, 24.0);
    list.text_scaled(bold, sx + (sd - bold.measure(marca) * marca_esc) * 0.5, sy + s(7.0), marca, cor, marca_esc);

    let texto_x = sx + sd + s(16.0);
    let largura_texto = w - texto_x - s(24.0);
    list.text_scaled(bold, texto_x, s(22.0), "FIREWALL DO WINDOWS", alpha(cor, 0.95), em(bold, 11.0));
    let pergunta = match estado {
        Estado::Feito { permitiu: true, .. } => "Rede liberada para este app",
        Estado::Feito { permitiu: false, .. } => "Acesso à rede recusado",
        Estado::Erro { .. } => "Não deu para responder",
        Estado::Respondendo { permitir: true, .. } => "Liberando a rede…",
        Estado::Respondendo { .. } => "Recusando…",
        Estado::Pergunta { .. } => "Permitir acesso à rede?",
    };
    list.text_scaled(body, texto_x, s(40.0), pergunta, branco, em(body, 15.0));

    // O programa: o nome grande e a pasta (quase sempre o nome do jogo) embaixo.
    let pedido = estado.pedido();
    let nome_esc = em(bold, 21.0);
    let nome = bold.elide(&pedido.nome(), (w - esquerda * 2.0) / nome_esc);
    list.text_scaled(bold, esquerda, s(86.0), &nome, branco, nome_esc);
    let detalhe = match estado {
        Estado::Erro { motivo, .. } => motivo.clone(),
        _ => {
            let pasta = pedido.pasta();
            if pasta.is_empty() { "Redes públicas e privadas".to_string() } else { format!("{pasta}  ·  redes públicas e privadas") }
        }
    };
    let det_esc = em(body, 13.0);
    let detalhe = body.elide(&detalhe, (w - esquerda * 2.0) / det_esc);
    list.text_scaled(body, esquerda, s(116.0), &detalhe, if matches!(estado, Estado::Erro { .. }) { vermelho } else { suave }, det_esc);
    let _ = largura_texto;

    // Os botões. Antes de armar, apagados, e um fio enche embaixo deles.
    let (pronto, ativo) = match estado {
        Estado::Pergunta { pronto, .. } => (*pronto, *pronto >= 1.0),
        Estado::Erro { .. } => (1.0, true),
        _ => (1.0, false),
    };
    let opac = if ativo { 1.0 } else { 0.42 };
    let by = s(150.0);
    let bh = s(40.0);
    let bw = (w - esquerda * 2.0 - s(12.0)) * 0.5;
    let botoes = [(Button::Accept, "Permitir", 0.0, verde), (Button::Back, "Recusar", bw + s(12.0), vermelho)];
    for (botao, rotulo, dx, tom) in botoes {
        let x = esquerda + dx;
        let escolhido = matches!(estado, Estado::Respondendo { permitir, .. } if *permitir == (botao == Button::Accept));
        let fundo = if escolhido { alpha(tom, 0.30) } else { alpha(rgb(0xffffff), 0.08 * opac) };
        list.bordered(x, by, bw, bh, fundo, alpha(tom, 0.55 * opac), s(1.2), bh * 0.5);
        let icone = s(24.0);
        let rot_esc = em(bold, 15.0);
        let total = icone + s(8.0) + bold.measure(rotulo) * rot_esc;
        let ix = x + (bw - total) * 0.5;
        let iy = by + (bh - icone) * 0.5;
        if ui.controller_art {
            list.controller_icon(ui, botao, ix, iy, icone, alpha(branco, opac));
        } else {
            let letra = if botao == Button::Accept { "A" } else { "B" };
            list.rect(ix, iy, icone, icone, alpha(tom, 0.35 * opac), icone * 0.5);
            let l_esc = em(bold, 13.0);
            list.text_scaled(bold, ix + (icone - bold.measure(letra) * l_esc) * 0.5, iy + s(4.0), letra, alpha(branco, opac), l_esc);
        }
        list.text_scaled(bold, ix + icone + s(8.0), by + (bh - s(18.0)) * 0.5, rotulo, alpha(branco, opac), rot_esc);
    }
    if pronto < 1.0 {
        let fio = w - esquerda * 2.0;
        list.rect(esquerda, by + bh + s(9.0), fio, s(3.0), alpha(rgb(0xffffff), 0.12), s(1.5));
        list.rect(esquerda, by + bh + s(9.0), fio * pronto, s(3.0), alpha(ambar, 0.85), s(1.5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOIS_AVISOS: &str = "<Events><Event xmlns='x'><System><EventID>2097</EventID><TimeCreated SystemTime='2026-12-17T01:45:55.4020737Z'/></System><EventData>\
<Data Name='RuleId'>UDP Query User{3EDC}C:\\jogos\\Meu Jogo &amp; Cia\\Binaries\\Win64\\jogo.exe</Data><Data Name='RuleName'>jogo.exe</Data>\
<Data Name='ApplicationPath'>C:\\jogos\\Meu Jogo &amp; Cia\\Binaries\\Win64\\jogo.exe</Data><Data Name='Direction'>1</Data><Data Name='Action'>2</Data>\
<Data Name='ModifyingApplication'>C:\\WINDOWS\\System32\\svchost.exe</Data></EventData></Event>\
<Event xmlns='x'><System><EventID>2097</EventID><TimeCreated SystemTime='2026-12-17T01:45:12.8226167Z'/></System><EventData>\
<Data Name='RuleId'>TCP Query User{A1D1}C:\\app\\velho.exe</Data><Data Name='RuleName'>velho.exe</Data>\
<Data Name='ApplicationPath'>C:\\app\\velho.exe</Data><Data Name='Direction'>1</Data><Data Name='Action'>2</Data>\
<Data Name='ModifyingApplication'>C:\\WINDOWS\\System32\\svchost.exe</Data></EventData></Event>\
<Event xmlns='x'><System><EventID>2097</EventID><TimeCreated SystemTime='2026-12-17T01:45:50.0000000Z'/></System><EventData>\
<Data Name='RuleId'>{1234-regra-de-instalador}</Data><Data Name='RuleName'>Steam</Data>\
<Data Name='ApplicationPath'>C:\\steam\\steam.exe</Data><Data Name='Direction'>1</Data><Data Name='Action'>3</Data>\
<Data Name='ModifyingApplication'>C:\\steam\\setup.exe</Data></EventData></Event></Events>";

    /// O caminho inteiro de verdade, sem tela: ELEVADO, com `VITRINE_FW_EXE` apontando um
    /// programa que abre uma porta. Roda com `--ignored`.
    #[test]
    #[ignore]
    fn sem_o_aviso_do_windows_o_tungsten_pergunta_e_responde() {
        let modelo = std::env::var("VITRINE_FW_EXE").expect("VITRINE_FW_EXE");
        let dados = std::env::temp_dir().join(format!("vitrine-fw-{}", std::process::id()));
        std::env::set_var("LOCALAPPDATA", &dados);
        let antes = std::process::Command::new("powershell").args(["-NoProfile", "-Command", "(Get-NetFirewallProfile).NotifyOnListen -join ','"]).output().unwrap();
        let antes = String::from_utf8_lossy(&antes.stdout).trim().to_string();
        assert!(assumir_avisos(), "precisa rodar elevado");
        struct Devolve;
        impl Drop for Devolve { fn drop(&mut self) { devolver_avisos(); } }
        let devolve = Devolve;
        let servico = Servico::start();
        let pasta = std::path::Path::new(&modelo).parent().unwrap().to_path_buf();
        let selo = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        let mut resultados = Vec::new();
        for (letra, sim) in [("s", true), ("n", false)] {
            let alvo = pasta.join(format!("fw_{letra}_{selo}.exe"));
            std::fs::copy(&modelo, &alvo).unwrap();
            // Pelo Explorer: sem elevação, como um jogo comum.
            std::process::Command::new("explorer.exe").arg(&alvo).spawn().unwrap();
            let t0 = Instant::now();
            let pedido = loop {
                if let Some(p) = servico.todos().into_iter().find(|p| p.caminho.eq_ignore_ascii_case(alvo.to_str().unwrap())) { break Some(p); }
                if t0.elapsed() > Duration::from_secs(20) { break None; }
                std::thread::sleep(Duration::from_millis(50));
            };
            let dialogos_do_windows = unsafe { dialogos() }.len();
            let pedido = pedido.unwrap_or_else(|| panic!("{alvo:?} não virou pedido"));
            eprintln!("{letra}: pedido em {:.1} s, diálogo do windows: {}, dialogo={}", t0.elapsed().as_secs_f32(), dialogos_do_windows, pedido.dialogo);
            servico.responder(&pedido, sim);
            let resposta = loop {
                if let Some(r) = servico.resposta() { break r; }
                std::thread::sleep(Duration::from_millis(20));
            };
            let acao = std::process::Command::new("powershell").args(["-NoProfile", "-Command",
                &format!("Get-NetFirewallApplicationFilter | ? {{ $_.Program -eq '{}' }} | Get-NetFirewallRule | % {{ \"$($_.Action)/$($_.Profile)\" }}", alvo.display())]).output().unwrap();
            let acao = String::from_utf8_lossy(&acao.stdout).trim().to_string();
            eprintln!("{letra}: resposta {resposta:?}, regra {acao}");
            std::thread::sleep(Duration::from_secs(2));
            let de_novo = servico.todos().iter().any(|p| p.caminho.eq_ignore_ascii_case(alvo.to_str().unwrap()));
            let _ = std::process::Command::new("taskkill").args(["/f", "/im", alvo.file_name().unwrap().to_str().unwrap()]).output();
            resultados.push((pedido.dialogo, dialogos_do_windows, resposta, acao, de_novo, sim));
        }
        drop(devolve);
        let depois = std::process::Command::new("powershell").args(["-NoProfile", "-Command", "(Get-NetFirewallProfile).NotifyOnListen -join ','"]).output().unwrap();
        let depois = String::from_utf8_lossy(&depois.stdout).trim().to_string();
        eprintln!("aviso do windows antes={antes} depois={depois}");
        assert_eq!(antes, depois, "o aviso do Windows não voltou como estava");
        for (dialogo, janelas, resposta, acao, de_novo, sim) in resultados {
            assert!(!dialogo && janelas == 0, "o Windows abriu o diálogo");
            assert!(matches!(resposta, Resposta::Feita { permitiu, .. } if permitiu == sim));
            assert!(acao.starts_with(if sim { "Allow" } else { "Block" }), "regra {acao}");
            assert!(!de_novo, "perguntou de novo depois de respondido");
        }
    }

    #[test]
    fn a_tabela_do_windows_vira_portas() {
        // Duas linhas TCP IPv4 (24 bytes): 0.0.0.0:7777 do pid 900, e 127.0.0.1:5000 do 901.
        let mut buf = 2u32.to_le_bytes().to_vec();
        for (end, porta, pid) in [([0u8, 0, 0, 0], 7777u16, 900u32), ([127, 0, 0, 1], 5000, 901)] {
            buf.extend(2u32.to_le_bytes()); // estado
            buf.extend(end);
            buf.extend([(porta >> 8) as u8, porta as u8, 0, 0]);
            buf.extend([0u8; 8]);
            buf.extend(pid.to_le_bytes());
        }
        let linhas = linhas_de_tabela(&buf, 24, 4, 8, 20, false, true);
        assert_eq!(linhas, vec![(900, 7777, false, true), (901, 5000, true, true)]);
        assert!(porta_conta(&linhas[0]));
        assert!(!porta_conta(&linhas[1]), "só no próprio PC não passa pelo Firewall");
        // UDP: porta fixa de jogo conta; a sorteada pelo Windows e o mDNS não.
        assert!(porta_conta(&(1, 27015, false, false)));
        assert!(!porta_conta(&(1, 61234, false, false)));
        assert!(!porta_conta(&(1, 5353, false, false)));
        // Tabela cortada não derruba nada.
        assert!(linhas_de_tabela(&buf[..30], 24, 4, 8, 20, false, true).len() == 1);
    }

    #[test]
    fn o_caminho_da_regra_e_expandido() {
        std::env::set_var("VITRINE_TESTE_PASTA", "C:\\Jogos");
        assert_eq!(expandir("%VITRINE_TESTE_PASTA%\\Jogo\\Jogo.exe"), "c:\\jogos\\jogo\\jogo.exe");
        assert_eq!(expandir("%NAO_EXISTE_X%\\a.exe"), "%nao_existe_x%\\a.exe");
        assert_eq!(expandir("100%"), "100%");
    }

    #[test]
    fn o_instante_do_registro_vira_segundos() {
        // 2026-12-17T01:45:55Z, conferido com `date -d ... +%s`.
        assert_eq!(instante("2026-12-17T01:45:55Z"), Some(1_797_471_955.0)); // python: calendar.timegm
        assert_eq!(instante("1970-01-01T00:00:00Z"), Some(0.0));
        let fracao = instante("2026-12-17T01:45:55.4020737Z").unwrap();
        assert!((fracao - 1_797_471_955.402_073_7).abs() < 1e-3);
        assert_eq!(instante("lixo"), None);
    }

    #[test]
    fn so_a_regra_de_aviso_conta() {
        let regras = regras_de_aviso(DOIS_AVISOS);
        // A regra de um instalador (permitindo, feita por outro programa) fica de fora.
        assert_eq!(regras.len(), 2);
        assert_eq!(regras[0].1, "C:\\jogos\\Meu Jogo & Cia\\Binaries\\Win64\\jogo.exe");
        assert_eq!(regras[0].2, "jogo.exe");
        assert_eq!(regras[1].2, "velho.exe");
    }

    #[test]
    fn cada_aviso_fica_com_a_regra_do_seu_instante() {
        let regras = regras_de_aviso(DOIS_AVISOS);
        let t = |iso: &str| instante(iso).unwrap();
        assert_eq!(par_do_aviso(t("2026-12-17T01:45:55.9Z"), &regras, &[]).unwrap().2, "jogo.exe");
        assert_eq!(par_do_aviso(t("2026-12-17T01:45:13Z"), &regras, &[]).unwrap().2, "velho.exe");
        // Longe de qualquer regra: não é aviso do Firewall (outro diálogo do sistema).
        assert_eq!(par_do_aviso(t("2026-12-17T02:30:00Z"), &regras, &[]), None);
    }

    #[test]
    fn o_segundo_aviso_nunca_fica_com_a_regra_do_primeiro() {
        // Achado no teste real: dois avisos com 5 s entre eles, e a regra do segundo ainda
        // fora do registro. O segundo pegava a do primeiro, e o A liberaria o programa errado.
        let regras = regras_de_aviso(DOIS_AVISOS);
        let t = |iso: &str| instante(iso).unwrap();
        let primeiro = par_do_aviso(t("2026-12-17T01:45:13Z"), &regras, &[]).unwrap();
        let usadas = vec![(primeiro.1.clone(), primeiro.0)];
        // O segundo nasce 2 s depois do primeiro: a regra do primeiro está na folga, mas tem dono.
        assert_eq!(par_do_aviso(t("2026-12-17T01:45:15Z"), &regras, &usadas), None);
        // A regra do segundo chega ao registro: agora sim.
        assert_eq!(par_do_aviso(t("2026-12-17T01:45:55Z"), &regras, &usadas).unwrap().2, "jogo.exe");
    }

    #[test]
    fn o_cartao_diz_o_programa_e_a_pasta_do_jogo() {
        let p = |caminho: &str| Pedido { pid: 1, criado: 0.0, caminho: caminho.into(), regra: "regra.exe".into(), dialogo: true };
        let jogo = p("C:\\jogos\\Meu Jogo & Cia\\Binaries\\Win64\\jogo.exe");
        assert_eq!(jogo.nome(), "jogo");
        assert_eq!(jogo.pasta(), "Meu Jogo & Cia");
        assert_eq!(p("C:\\vitrine\\phantom blade zero [06d508e5]\\phantom.blade.zero-insaneramzes\\platform\\steam\\pbz.exe").pasta(), "phantom.blade.zero-insaneramzes");
        assert_eq!(p("C:\\app.exe").pasta(), "");
        assert_eq!(p("").nome(), "regra.exe");
    }
}
