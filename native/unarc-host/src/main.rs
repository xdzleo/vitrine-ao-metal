//! Desempacota um repack FreeArc (`.doi`, `.arc`) chamando o `unarc.dll` do
//! próprio repack, e relata progresso de verdade.
//!
//! POR QUE UM PROCESSO SEPARADO, e não uma função no addon nativo: o
//! `unarc.dll` é **32 bits**, e o Hydra é x64. Um processo x64 não carrega uma
//! DLL x86 — não é preferência de arquitetura, é impossibilidade do carregador
//! do Windows. Por isso este binário é compilado para `i686-pc-windows-msvc`.
//!
//! POR QUE ISTO EXISTE: o instalador do repack não instala sozinho. MEDIDO num
//! repack DODI de 2026 — o `Setup.exe` mostra um bloqueio que pede a tecla para
//! cima e depois uma tela com um botão "Install", e nenhum switch desliga isso:
//! o script dele não lê a linha de comando, então não tem como saber que
//! deveria ser silencioso. Com `/VERYSILENT` ele fica parado para sempre.
//!
//! Chamando o descompactador direto, a instalação acontece sem tela nenhuma —
//! e o progresso vem do próprio descompactador, a cada 128 KB, em vez de ser
//! deduzido de fora.
//!
//! CONTRATO DO `unarc.dll`, obtido medindo e não de documentação:
//!   - `FreeArcExtract` é **cdecl**; o callback é **stdcall**. Trocar os dois
//!     derruba o processo na primeira ou na terceira chamada, com violação de
//!     acesso ou cookie de pilha estourado — foi assim que a combinação certa
//!     apareceu.
//!   - No callback, `i1` é o valor em MEGABYTES e `i2` em BYTES. Não são as
//!     metades alta e baixa de um valor de 64 bits: `origsize i1=754
//!     i2=790952303` e 790952303/1048576 = 754,3. O `i2` estoura acima de 4 GB,
//!     e é justamente para isso que o `i1` serve.

use std::env;
use std::ffi::{CStr, CString};
use std::io::Write;
use std::os::raw::{c_char, c_int};
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

mod cls_shim;

type Callback = extern "system" fn(*const c_char, c_int, c_int, *const c_char) -> c_int;

// `extern "C"` = cdecl. Dez argumentos porque é a forma que todo script de
// repack usa; os não utilizados vão nulos.
type FreeArcExtract = extern "C" fn(
    Callback,
    *const c_char,
    *const c_char,
    *const c_char,
    *const c_char,
    *const c_char,
    *const c_char,
    *const c_char,
    *const c_char,
    *const c_char,
    *const c_char,
) -> c_int;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> *mut core::ffi::c_void;
    fn GetProcAddress(module: *mut core::ffi::c_void, name: *const c_char) -> *mut core::ffi::c_void;
    fn GetLastError() -> u32;
}

/// Carrega uma DLL pelo caminho, em UTF-16. NUNCA PELA VERSÃO "A": ela lê os bytes
/// como a página de código ANSI, e o caminho daqui é UTF-8. A pasta de trabalho fica
/// em `%TEMP%`, dentro do perfil: com um usuário "João", `LoadLibraryA` procurava
/// "JoÃ£o" e falhava com o erro 126.
pub(crate) fn carregar(caminho: &std::path::Path) -> *mut core::ffi::c_void {
    use std::os::windows::ffi::OsStrExt;
    let largo: Vec<u16> = caminho.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    unsafe { LoadLibraryW(largo.as_ptr()) }
}

/// Total a ler do arquivo atual, em bytes.
static TOTAL: AtomicU64 = AtomicU64::new(0);
/// Já lido do arquivo atual.
static READ: AtomicU64 = AtomicU64::new(0);
/// Somatório dos arquivos já concluídos, para o progresso da fila inteira.
static BASE: AtomicU64 = AtomicU64::new(0);
/// Total da fila inteira, conhecido antes de começar.
static GRAND_TOTAL: AtomicU64 = AtomicU64::new(0);
/// Quando a última linha de progresso saiu (ms desde a época).
static LAST_EMIT: AtomicI64 = AtomicI64::new(0);

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// `--progresso <arquivo>`: as linhas vão também para um arquivo. ÚNICA MUDANÇA
/// em relação ao fork, e por necessidade: o `cls-lolz` dos repacks cria memória
/// compartilhada em `Global\`, que só um processo elevado pode criar ("Can't
/// create read mapping!" sem elevação). Elevado pelo `runas`, este processo não
/// tem como devolver a saída padrão a quem o abriu.
static PROGRESSO: std::sync::Mutex<Option<std::fs::File>> = std::sync::Mutex::new(None);

fn emit(line: &str) {
    let stdout = std::io::stdout();
    let mut handle = stdout.lock();
    let _ = writeln!(handle, "{line}");
    let _ = handle.flush();
    if let Ok(mut arquivo) = PROGRESSO.lock() {
        if let Some(arquivo) = arquivo.as_mut() {
            let _ = writeln!(arquivo, "{line}");
            let _ = arquivo.flush();
        }
    }
}

/// Escapa para JSON. Nome de arquivo dentro de repack traz barra invertida e
/// aspas com frequência, e uma linha quebrada estraga o fluxo inteiro.
fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// O par (megabytes, bytes) virando um número só.
fn value_of(mb: c_int, bytes: c_int) -> u64 {
    if mb < 4096 {
        bytes as u32 as u64
    } else {
        mb as u32 as u64 * 1_048_576
    }
}

/// UMA LINHA A CADA 250 ms, no máximo.
///
/// NÃO É ENFEITE: o callback é chamado a cada 128 KB. Num repack de 108 GB isso
/// dá umas 850 mil chamadas, e escrever uma linha em cada uma inundaria o pipe,
/// gastaria mais tempo em E/S de texto que em descompactar, e entregaria ao
/// Hydra 850 mil eventos para desenhar uma barra que muda 100 vezes.
const EMIT_INTERVAL_MS: i64 = 250;

fn emit_progress(force: bool) {
    let now = now_ms();
    let last = LAST_EMIT.load(Ordering::Relaxed);

    if !force && now - last < EMIT_INTERVAL_MS {
        return;
    }
    LAST_EMIT.store(now, Ordering::Relaxed);

    let done = BASE.load(Ordering::Relaxed) + READ.load(Ordering::Relaxed);
    let grand = GRAND_TOTAL.load(Ordering::Relaxed);

    emit(&format!(
        r#"{{"event":"progress","read":{done},"total":{grand}}}"#
    ));
}

extern "system" fn callback(
    what: *const c_char,
    i1: c_int,
    i2: c_int,
    str_param: *const c_char,
) -> c_int {
    if what.is_null() {
        return 0;
    }

    // SAFETY: `what` é uma constante estática dentro do unarc.dll.
    let tag = unsafe { CStr::from_ptr(what) }.to_string_lossy();

    match tag.as_ref() {
        "total" => {
            TOTAL.store(value_of(i1, i2), Ordering::Relaxed);
            // Quem chama confere contra o tamanho do arquivo: é o que diz se o
            // "read" é posição no arquivo (e dá para liberar o que ficou para trás).
            emit(&format!(r#"{{"event":"total","bytes":{}}}"#, value_of(i1, i2)));
        }
        "read" => {
            READ.store(value_of(i1, i2), Ordering::Relaxed);
            emit_progress(false);
        }
        "filename" => {
            // SÓ AQUI o quarto parâmetro é um ponteiro válido. Nas outras
            // chamadas ele traz lixo — desreferenciar sempre derruba o
            // processo, e foi exatamente assim que a primeira versão morreu.
            if !str_param.is_null() {
                let name = unsafe { CStr::from_ptr(str_param) }.to_string_lossy();
                emit(&format!(
                    r#"{{"event":"file","name":"{}"}}"#,
                    json_escape(&name)
                ));
            }
        }
        "error" => {
            /* A MENSAGEM DO PRÓPRIO UNARC ("unsupported compression method",
             * "archive data corrupted"). Para "error", o quarto parâmetro É a
             * mensagem — medido no unarc.dll da FitGirl. Sem isso, toda falha
             * virava "falhou com código -1" e a causa se perdia. O ponteiro
             * baixo demais é tratado como ausente. */
            let texto = if !str_param.is_null() && (str_param as usize) > 0x10000 {
                unsafe { CStr::from_ptr(str_param) }.to_string_lossy().chars().take(300).collect::<String>()
            } else {
                String::new()
            };
            emit(&format!(
                r#"{{"event":"unarc_error","code":{i1},"message":"{}"}}"#,
                json_escape(&texto)
            ));
        }
        _ => {}
    }

    // 0 SEGUE, qualquer outra coisa aborta. Nunca abortamos daqui: cancelar é
    // decisão de quem chamou, e a única forma segura é matar o processo.
    0
}

fn fail(message: &str) -> ! {
    emit(&format!(
        r#"{{"event":"error","message":"{}"}}"#,
        json_escape(message)
    ));
    std::process::exit(1);
}

struct Args {
    dll: String,
    dest: String,
    temp: Option<String>,
    progresso: Option<String>,
    archives: Vec<String>,
}

fn parse_args() -> Args {
    let mut dll = None;
    let mut dest = None;
    let mut temp = None;
    let mut progresso = None;
    let mut archives = Vec::new();

    let mut it = env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--dll" => dll = it.next(),
            "--dest" => dest = it.next(),
            "--temp" => temp = it.next(),
            "--progresso" => progresso = it.next(),
            other => archives.push(other.to_string()),
        }
    }

    match (dll, dest) {
        (Some(dll), Some(dest)) if !archives.is_empty() => Args {
            dll,
            dest,
            temp,
            progresso,
            archives,
        },
        _ => {
            eprintln!("uso: unarc_host --dll <unarc.dll> --dest <pasta> [--temp <pasta>] <arquivo...>");
            std::process::exit(2);
        }
    }
}

/* O `arc.ini` DA DODI ANTIGA DECLARA UM `lzma` EXTERNO (`lzma d lzma{:option}
 * <stdin> <stdout>`), e com `-cfg` ele toma o lugar do lzma que o `unarc.dll`
 * já traz. O ÍNDICE do arquivo é lzma: medido no Attack on Titan 2, com o
 * `arc.ini` inteiro nada abre ("decompression of control block failed"); sem a
 * seção do lzma, o índice abre e os outros externos continuam valendo.
 *
 * O `.ini` do repack não é tocado: a versão sem a seção vai num arquivo ao lado. */
fn ini_without_external_lzma(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut skipping = false;
    let mut changed = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            let names = trimmed
                .trim_start_matches('[')
                .trim_end_matches(']')
                .trim()
                .to_ascii_lowercase();
            skipping = names
                .strip_prefix("external compressor:")
                .is_some_and(|n| n.split(',').any(|n| n.trim() == "lzma"));
            changed |= skipping;
        }
        if !skipping {
            out.push_str(line);
            out.push_str("\r\n");
        }
    }
    changed.then_some(out)
}

fn without_external_lzma(ini: &std::path::Path) -> std::path::PathBuf {
    let Ok(bytes) = std::fs::read(ini) else { return ini.to_path_buf() };
    // Latin-1 de ida e volta: o .ini não é necessariamente UTF-8.
    let text: String = bytes.iter().map(|&b| b as char).collect();
    let Some(clean) = ini_without_external_lzma(&text) else { return ini.to_path_buf() };
    let copy = ini.with_file_name("arc.vitrine.ini");
    let bytes: Vec<u8> = clean.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect();
    if std::fs::write(&copy, bytes).is_ok() { copy } else { ini.to_path_buf() }
}

#[cfg(test)]
mod tests {
    use super::ini_without_external_lzma;

    #[test]
    fn o_lzma_externo_sai_e_o_resto_fica() {
        let ini = "[External compressor:pzlib3]\nunpackcmd = pzlib d\n\n[External compressor:lzma]\n\nheader = 0\nunpackcmd = lzma d lzma{:option} <stdin> <stdout>\n\n[External compressor:lz64]\nunpackcmd = lz64 d\n";
        let limpo = ini_without_external_lzma(ini).unwrap();
        assert!(limpo.contains("pzlib3") && limpo.contains("lz64 d"));
        assert!(!limpo.contains("lzma"));
        assert!(ini_without_external_lzma("[External compressor:srep]\nunpackcmd = srep d\n").is_none(), "sem lzma externo, vale o arquivo do repack");
    }
}

fn main() {
    let args = parse_args();
    // Os descompactadores que as pontes lançam morrem junto com este processo.
    cls_shim::kill_children_on_exit();
    if let Some(caminho) = &args.progresso {
        if let Ok(mut arquivo) = PROGRESSO.lock() {
            *arquivo = std::fs::File::create(caminho).ok();
        }
    }

    // O TOTAL DA FILA ANTES DE COMEÇAR. É o que permite uma barra única de 0 a
    // 100 numa fila de três arquivos, em vez de três barras que reiniciam.
    let grand: u64 = args
        .archives
        .iter()
        .filter_map(|path| std::fs::metadata(path).ok())
        .map(|meta| meta.len())
        .sum();
    GRAND_TOTAL.store(grand, Ordering::Relaxed);

    emit(&format!(
        r#"{{"event":"start","archives":{},"total":{grand}}}"#,
        args.archives.len()
    ));

    // O DIRETÓRIO DE TRABALHO VAI PRA PASTA DA DLL, e não é detalhe: é lá que
    // os compressores externos (`cls-srep`, `cls-lolz`, `xtool`) são achados.
    // O `arc.ini` em si vai por `-cfg` (abaixo): o diretório não basta para ele.
    if let Some(folder) = std::path::Path::new(&args.dll).parent() {
        let _ = env::set_current_dir(folder);
    }

    let module = carregar(std::path::Path::new(&args.dll));
    if module.is_null() {
        let code = unsafe { GetLastError() };
        // 193 = ERRO_BAD_EXE_FORMAT: quase sempre é bitness trocada, e essa
        // dica economiza a tarde de quem for depurar.
        let hint = if code == 193 {
            " (formato inválido — a dll é 32 bits e este processo precisa ser 32 bits também)"
        } else {
            ""
        };
        fail(&format!("não consegui carregar {}: erro {code}{hint}", args.dll));
    }

    // As pontes CLS da pasta, ajustadas antes de o unarc carregá-las (ver `cls_shim`).
    if let Some(folder) = std::path::Path::new(&args.dll).parent() {
        cls_shim::prepare(folder);
    }

    let symbol = CString::new("FreeArcExtract").unwrap();
    let address = unsafe { GetProcAddress(module, symbol.as_ptr()) };
    if address.is_null() {
        fail("FreeArcExtract não existe nesta dll");
    }

    // SAFETY: assinatura confirmada contra o binário real.
    let extract: FreeArcExtract = unsafe { std::mem::transmute(address) };

    let dest_arg = CString::new(format!("-dp{}", args.dest))
        .unwrap_or_else(|_| fail("pasta de destino inválida"));
    let temp_arg = args
        .temp
        .as_ref()
        .and_then(|folder| CString::new(format!("-w{folder}")).ok());

    /* `-cfg<arc.ini>`: É ASSIM QUE O UNARC CONHECE OS COMPRESSORES EXTERNOS.
     * O diretório de trabalho na pasta da dll NÃO basta: medido no 9 Monkeys of
     * Shaolin (FitGirl), sem `-cfg` o primeiro bloco falha com "unsupported
     * compression method"; com ele, desempacota. É o que o ISDone do setup
     * passa. Só quando há `arc.ini` ao lado da dll. */
    let cfg_arg = std::path::Path::new(&args.dll)
        .parent()
        .map(|folder| folder.join("arc.ini"))
        .filter(|ini| ini.is_file())
        .map(|ini| without_external_lzma(&ini))
        .and_then(|ini| CString::new(format!("-cfg{}", ini.display())).ok());

    let command = CString::new("x").unwrap();
    // `-o+` sobrescreve sem perguntar. Sem isso o descompactador para na
    // primeira colisão esperando resposta que ninguém vai dar.
    let overwrite = CString::new("-o+").unwrap();

    let null = std::ptr::null();

    for (index, archive) in args.archives.iter().enumerate() {
        emit(&format!(
            r#"{{"event":"archive","index":{index},"path":"{}"}}"#,
            json_escape(archive)
        ));

        READ.store(0, Ordering::Relaxed);
        TOTAL.store(0, Ordering::Relaxed);

        let archive_c = CString::new(archive.as_str())
            .unwrap_or_else(|_| fail("caminho de arquivo inválido"));

        let temp_ptr = temp_arg.as_ref().map_or(null, |value| value.as_ptr());
        // A lista é terminada pelo primeiro nulo: o `-cfg`, quando existe, entra
        // antes do destino; sem ele, a ordem é a de sempre.
        let mut argv: Vec<*const c_char> = vec![command.as_ptr(), overwrite.as_ptr()];
        if let Some(cfg) = &cfg_arg { argv.push(cfg.as_ptr()); }
        argv.push(dest_arg.as_ptr());
        if !temp_ptr.is_null() { argv.push(temp_ptr); }
        argv.push(archive_c.as_ptr());
        argv.resize(10, null);

        let code = extract(
            callback, argv[0], argv[1], argv[2], argv[3], argv[4], argv[5], argv[6], argv[7], argv[8], argv[9],
        );

        if code != 0 {
            fail(&format!("{archive} falhou com código {code}"));
        }

        // O ARQUIVO INTEIRO CONTA, e não o quanto o callback relatou: o último
        // `read` chega antes dos bytes finais, e sem isto a barra fecharia cada
        // arquivo faltando alguns megabytes, errando cada vez mais ao longo da
        // fila.
        let size = std::fs::metadata(archive).map(|m| m.len()).unwrap_or(0);
        BASE.fetch_add(size, Ordering::Relaxed);
        READ.store(0, Ordering::Relaxed);
        emit_progress(true);
    }

    emit(r#"{"event":"done","code":0}"#);
}
