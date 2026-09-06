//! As capas: baixar, redimensionar, comprimir e guardar.
//!
//! POR QUE O WIC E NÃO UMA BIBLIOTECA: o Windows já traz um decodificador de
//! imagem que lê JPEG, PNG, WebP e HEIF, e um redimensionador com filtro
//! bicúbico de alta qualidade. É o mesmo código que o Explorer usa para
//! desenhar miniatura. Trazer uma biblioteca de decodificação seria adicionar
//! dependência para fazer pior o que o sistema já faz bem — e o custo dela
//! apareceria no tamanho do binário e na superfície de manutenção, não em
//! velocidade.
//!
//! POR QUE REDIMENSIONAR NA HORA DE GUARDAR, E NÃO NA HORA DE DESENHAR: a arte
//! do Xbox vem em tamanhos variados, às vezes muito maiores que o cartão.
//! Guardar o tamanho original custaria memória de vídeo à toa e obrigaria a
//! placa a filtrar mais do que precisa em todo quadro. Reduzir uma vez, com o
//! melhor filtro disponível, e guardar já no tamanho de exibição, é o oposto
//! disso: o custo é pago uma vez na vida e o resultado é melhor.
//!
//! O CACHE EM DISCO É O QUE FAZ ISSO VALER. Baixar e comprimir quinhentas capas
//! leva minutos. Fazer isso toda abertura seria inaceitável; fazer uma vez e
//! ler blocos prontos do disco é instantâneo.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use windows::core::{Interface, GUID, PCWSTR};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};

/// O tamanho em que toda capa é guardada.
///
/// Dois por três é a proporção da arte de capa, a mesma que o cartão usa. Os
/// dois valores são múltiplos de quatro porque o bloco de compressão é 4x4, e
/// são potências de dois porque isso deixa a placa livre para gerar níveis de
/// detalhe se um dia forem precisos.
pub const COVER_WIDTH: u32 = 512;
pub const COVER_HEIGHT: u32 = 768;
/// Um byte por pixel depois do BC7.
pub const COVER_BYTES: usize = (COVER_WIDTH * COVER_HEIGHT) as usize;

/// Prepara o COM para esta thread.
///
/// O WIC é COM, e COM exige inicialização por thread. Chamar mais de uma vez é
/// inofensivo — a segunda chamada devolve um aviso, não um erro — mas chamar
/// nenhuma faz toda criação de objeto falhar com "não inicializado".
pub fn init_com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

/// Decodifica uma imagem qualquer e devolve RGBA no tamanho pedido.
///
/// O filtro é o bicúbico de alta qualidade, que é o melhor que o WIC oferece
/// para redução. Fant seria mais rápido e borraria mais; para arte que a pessoa
/// olha de perto, a diferença aparece nas letras do título impresso na capa.
pub fn decode_to_rgba(
    bytes: &[u8],
    width: u32,
    height: u32,
) -> windows::core::Result<Vec<u8>> {
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;

        let stream = factory.CreateStream()?;
        // O WIC quer um ponteiro mutável mesmo só lendo; a cópia evita ter que
        // exigir um buffer mutável de quem chama.
        let mut owned = bytes.to_vec();
        stream.InitializeFromMemory(&mut owned)?;

        let decoder = factory.CreateDecoderFromStream(
            &stream,
            std::ptr::null(),
            WICDecodeMetadataCacheOnLoad,
        )?;
        let frame = decoder.GetFrame(0)?;

        let scaler = factory.CreateBitmapScaler()?;
        scaler.Initialize(
            &frame,
            width,
            height,
            WICBitmapInterpolationModeHighQualityCubic,
        )?;

        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppRGBA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;

        let stride = width * 4;
        let mut pixels = vec![0u8; (stride * height) as usize];
        converter.CopyPixels(std::ptr::null(), stride, &mut pixels)?;
        Ok(pixels)
    }
}

/// Baixa, redimensiona e comprime — o caminho completo de uma capa.
pub fn prepare(bytes: &[u8]) -> windows::core::Result<Vec<u8>> {
    let rgba = decode_to_rgba(bytes, COVER_WIDTH, COVER_HEIGHT)?;
    Ok(crate::bc7::encode(
        &rgba,
        COVER_WIDTH as usize,
        COVER_HEIGHT as usize,
    ))
}

/// Prepara muitas capas de uma vez, uma por núcleo.
///
/// POR QUE PARALELIZAR ISTO E NÃO O RESTO: comprimir uma capa custa vinte e
/// três milissegundos, e uma biblioteca de quinhentos títulos levaria doze
/// segundos numa thread só. É a única parte do programa onde o trabalho é
/// grande, independente entre itens e limitado por processador — as três
/// condições que fazem paralelizar valer. O laço de desenho não tem nenhuma
/// das três.
///
/// Sem biblioteca de paralelismo: são threads da biblioteca padrão dividindo um
/// intervalo de índices. Uma dependência inteira para distribuir um `for` seria
/// pagar caro por pouco.
pub fn prepare_many<F>(sources: &[(String, Vec<u8>)], mut on_ready: F) -> usize
where
    F: FnMut(&str, &[u8]),
{
    if sources.is_empty() {
        return 0;
    }

    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(sources.len());

    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::sync::Mutex::new(Vec::<(usize, Vec<u8>)>::new());

    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                // Cada thread tem o próprio COM: é exigência do modelo, e sem
                // isso a criação do decodificador falha na segunda thread.
                init_com();
                loop {
                    let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if index >= sources.len() {
                        break;
                    }
                    if let Ok(blocks) = prepare(&sources[index].1) {
                        results
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .push((index, blocks));
                    }
                }
            });
        }
    });

    let mut ready = results
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    // Ordenar antes de entregar: as threads terminam fora de ordem, e quem
    // recebe espera a mesma sequência da entrada.
    ready.sort_by_key(|(index, _)| *index);

    let count = ready.len();
    for (index, blocks) in ready {
        on_ready(&sources[index].0, &blocks);
    }
    count
}

/// Baixa, comprime e guarda um conjunto de capas.
///
/// Um só lugar para os dois donos de capa — a conta do Xbox e o catálogo —
/// porque o trabalho é idêntico e duplicá-lo significaria corrigir cada defeito
/// duas vezes.
///
/// EM LOTES DE OITO: quinhentos downloads simultâneos afogam a conexão e fazem
/// o serviço responder com recusa por excesso. Oito mantém a rede ocupada sem
/// passar do ponto.
///
/// O LOTE INTEIRO VAI JUNTO PARA A COMPRESSÃO, que é o gargalo: dividida pelos
/// núcleos ela custa 4,8 ms por capa em vez de 27,6, e isso só vale a pena com
/// um lote na mão. A compressão roda no pool de tarefas bloqueantes porque é
/// trabalho de processador e travaria as threads que cuidam da rede.
///
/// Devolve quantas capas novas ficaram prontas.
pub async fn fetch_and_store<F>(
    urls: &[String],
    cache_root: std::path::PathBuf,
    mut on_progress: F,
) -> usize
where
    F: FnMut(usize, usize),
{
    let cache = Cache::at(cache_root.clone());
    let pending: Vec<&String> = urls
        .iter()
        .filter(|url| !url.is_empty() && cache.get(url).is_none())
        .collect();

    if pending.is_empty() {
        return 0;
    }

    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
    else {
        return 0;
    };

    const BATCH: usize = 8;
    let total = pending.len();
    let mut done = 0usize;

    for chunk in pending.chunks(BATCH) {
        let mut downloads = Vec::with_capacity(chunk.len());
        for url in chunk {
            let client = client.clone();
            let url = (*url).clone();
            downloads.push(async move {
                let response = client.get(&url).send().await.ok()?;
                if !response.status().is_success() {
                    return None;
                }
                Some((url, response.bytes().await.ok()?.to_vec()))
            });
        }

        let mut sources: Vec<(String, Vec<u8>)> = Vec::with_capacity(chunk.len());
        for download in downloads {
            if let Some(pair) = download.await {
                sources.push(pair);
            }
        }

        let root = cache_root.clone();
        let encoded = tokio::task::spawn_blocking(move || {
            let cache = Cache::at(root);
            prepare_many(&sources, |key, blocks| {
                let _ = cache.put(key, blocks);
            })
        })
        .await
        .unwrap_or(0);

        done += encoded;
        on_progress(done, total);
    }

    done
}

/* ------------------------------------------------------------------ */
/* Cache em disco                                                     */
/* ------------------------------------------------------------------ */

/// Onde as capas já comprimidas ficam.
///
/// Um arquivo por capa, com o nome derivado da chave. Um arquivo único com
/// índice seria mais compacto, mas transformaria qualquer escrita parcial —
/// queda de energia no meio da primeira execução — em cache inteiro corrompido.
/// Arquivos separados perdem no máximo a capa que estava sendo escrita.
pub struct Cache {
    root: PathBuf,
}

impl Cache {
    pub fn open() -> Self {
        let root = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("Vitrine")
            .join("capas");

        let _ = std::fs::create_dir_all(&root);
        Self { root }
    }

    /// O mesmo cache, aberto por caminho já conhecido.
    ///
    /// Serve para atravessar fronteira de thread sem consultar o ambiente de
    /// novo: quem move o trabalho para outra thread leva o caminho junto.
    pub fn at(root: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&root);
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Nome estável derivado da chave. A chave é o endereço da arte, que muda
    /// quando a arte muda — então o cache se invalida sozinho.
    ///
    /// É público porque é a ponte entre os dois lados: o vetor de texturas é
    /// montado percorrendo os arquivos do disco, e para saber qual fatia é a de
    /// um jogo é preciso chegar ao mesmo nome a partir do endereço dele.
    pub fn file_name(key: &str) -> String {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in key.bytes() {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        format!("{hash:016x}")
    }

    fn path_for(&self, key: &str) -> PathBuf {
        self.root.join(format!("{}.bc7", Self::file_name(key)))
    }

    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        let blocks = std::fs::read(self.path_for(key)).ok()?;
        // Tamanho errado é cache de outra versão ou escrita interrompida;
        // descartar é mais barato que desenhar lixo.
        (blocks.len() == COVER_BYTES).then_some(blocks)
    }

    /// Grava primeiro num nome temporário e só então renomeia.
    ///
    /// A renomeação é atômica no sistema de arquivos, então nunca existe um
    /// arquivo com o nome final e conteúdo pela metade. Sem isso, uma queda no
    /// meio da escrita deixaria uma capa corrompida que o `get` aceitaria por
    /// ter o tamanho certo.
    pub fn put(&self, key: &str, blocks: &[u8]) -> std::io::Result<()> {
        let final_path = self.path_for(key);
        let temporary = final_path.with_extension("parcial");
        std::fs::write(&temporary, blocks)?;
        std::fs::rename(&temporary, &final_path)
    }

    /// Os arquivos de capa prontos, em ordem estável.
    ///
    /// Ordenar importa: a fatia de cada capa no vetor de texturas vem daqui, e
    /// uma ordem que mudasse entre aberturas trocaria as capas de lugar na
    /// grade sem nada ter mudado de verdade.
    pub fn files(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = std::fs::read_dir(&self.root)
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .filter(|path| path.extension().is_some_and(|e| e == "bc7"))
                    .collect()
            })
            .unwrap_or_default();
        out.sort();
        out
    }

    pub fn len(&self) -> usize {
        std::fs::read_dir(&self.root)
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .filter(|entry| entry.path().extension().is_some_and(|e| e == "bc7"))
                    .count()
            })
            .unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// O identificador de formato de pixel que o WIC usa para RGBA de oito bits por
/// canal. A constante não é exportada pelo `windows`, então vem escrita aqui —
/// é um valor fixo da especificação do WIC.
#[allow(non_upper_case_globals)]
const GUID_WICPixelFormat32bppRGBA: GUID = GUID::from_u128(0xf5c7ad2d_6a8d_43dd_a7a8_a29935261ae9);

#[allow(unused)]
fn unused_pcwstr() -> PCWSTR {
    PCWSTR::null()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nome_do_arquivo_e_estavel_e_distinto() {
        let cache = Cache {
            root: PathBuf::from("."),
        };
        let a = cache.path_for("https://exemplo/capa-a.jpg");
        let b = cache.path_for("https://exemplo/capa-b.jpg");

        assert_eq!(a, cache.path_for("https://exemplo/capa-a.jpg"));
        assert_ne!(a, b, "duas artes diferentes cairam no mesmo arquivo");
    }

    #[test]
    fn cache_recusa_arquivo_de_tamanho_errado() {
        let dir = std::env::temp_dir().join("vitrine-teste-capas");
        let _ = std::fs::create_dir_all(&dir);
        let cache = Cache { root: dir.clone() };

        cache.put("chave", &vec![0u8; 32]).unwrap();
        assert!(
            cache.get("chave").is_none(),
            "aceitou um arquivo que nao tem o tamanho de uma capa"
        );

        cache.put("chave", &vec![0u8; COVER_BYTES]).unwrap();
        assert!(cache.get("chave").is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
