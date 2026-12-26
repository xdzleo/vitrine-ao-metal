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

use windows::core::{GUID, PCWSTR, Interface};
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

/// O tamanho do ícone de conquista.
///
/// POR QUE 128 E NÃO O TAMANHO DA CAPA: o ícone aparece num quadrado de trinta
/// e seis pontos na lista. Guardá-lo em 512 seria reservar vinte e quatro vezes
/// a memória de vídeo para desenhar a mesma coisa — a placa jogaria fora quase
/// tudo na filtragem. 128 dá margem de sobra para telas grandes e ainda cabe em
/// dezesseis kilobytes por ícone.
///
/// QUADRADO porque a arte de conquista do Xbox é quadrada, e esticá-la para a
/// proporção da capa deformaria todas elas.
pub const ICON_SIDE: u32 = 128;
pub const ICON_BYTES: usize = (ICON_SIDE * ICON_SIDE) as usize;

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

/// Balanced COM scope for reusable worker threads (including S_FALSE).
pub(crate) struct ImageCom(bool);
impl ImageCom {
    pub(crate) fn new() -> Self {
        Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() })
    }
}
impl Drop for ImageCom {
    fn drop(&mut self) {
        if self.0 { unsafe { windows::Win32::System::Com::CoUninitialize() } }
    }
}

/// Classical box art keeps its entire front, centered without stretching or
/// cropping titles. XboxUnity landscape images contain back + spine + front.
/// Padding is opaque and uses the dashboard's navy; no shader work per frame.
pub(crate) fn decode_fitted(bytes: &[u8], width: u32, height: u32, jacket: bool) -> windows::core::Result<Vec<u8>> {
    let invalid = || windows::core::Error::from(windows::Win32::Foundation::E_INVALIDARG);
    if bytes.len() > 8 * 1024 * 1024 || width == 0 || height == 0 || width > 4096 || height > 4096 { return Err(invalid()); }
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = factory.CreateStream()?;
        let mut owned = bytes.to_vec();
        stream.InitializeFromMemory(&mut owned)?;
        let decoder = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?;
        let frame = decoder.GetFrame(0)?;
        let (mut source_w, mut source_h) = (0u32, 0u32);
        frame.GetSize(&mut source_w, &mut source_h)?;
        if source_w == 0 || source_h == 0 || source_w > 16384 || source_h > 16384
            || source_w as u64 * source_h as u64 > 64 * 1024 * 1024 { return Err(invalid()); }
        let mut source: IWICBitmapSource = frame.cast()?;
        if jacket && source_w > source_h {
            let left = (source_w as f64 * 0.528).round() as u32;
            source_w -= left;
            let clip = factory.CreateBitmapClipper()?;
            clip.Initialize(&source, &WICRect { X: left as i32, Y: 0, Width: source_w as i32, Height: source_h as i32 })?;
            source = clip.cast()?;
        }
        let (scaled_w, scaled_h) = fitted_size(source_w, source_h, width, height);
        let scaler = factory.CreateBitmapScaler()?;
        scaler.Initialize(&source, scaled_w, scaled_h, WICBitmapInterpolationModeHighQualityCubic)?;
        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(&scaler, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut scaled = vec![0; (scaled_w * scaled_h * 4) as usize];
        converter.CopyPixels(std::ptr::null(), scaled_w * 4, &mut scaled)?;
        let mut pixels = vec![0; (width * height * 4) as usize];
        for px in pixels.chunks_exact_mut(4) { px.copy_from_slice(&[12, 18, 30, 255]); }
        let (x, y) = ((width - scaled_w) / 2, (height - scaled_h) / 2);
        for row in 0..scaled_h {
            let src = &scaled[(row * scaled_w * 4) as usize..((row + 1) * scaled_w * 4) as usize];
            let start = (((y + row) * width + x) * 4) as usize;
            // Composite alpha once on the worker; BC7 texture remains opaque.
            for (from, to) in src.chunks_exact(4).zip(pixels[start..start + src.len()].chunks_exact_mut(4)) {
                let alpha = from[3] as u32;
                for c in 0..3 { to[c] = ((from[c] as u32 * alpha + to[c] as u32 * (255 - alpha) + 127) / 255) as u8; }
            }
        }
        Ok(pixels)
    }
}

fn fitted_size(sw: u32, sh: u32, w: u32, h: u32) -> (u32, u32) {
    if sw as u64 * h as u64 > sh as u64 * w as u64 {
        (w, ((sh as u64 * w as u64 + sw as u64 / 2) / sw as u64).max(1).min(h as u64) as u32)
    } else {
        (((sw as u64 * h as u64 + sh as u64 / 2) / sh as u64).max(1).min(w as u64) as u32, h)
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
    prepare_sized(bytes, COVER_WIDTH, COVER_HEIGHT)
}

/// O mesmo caminho, num tamanho qualquer.
///
/// Existe porque a arte de conquista e a de capa passam pelo mesmo moedor —
/// decodificar, reduzir com o melhor filtro, comprimir em BC7 — e so diferem
/// no tamanho de saida. Duplicar isso seria manter dois lugares para o mesmo
/// defeito.
pub fn prepare_sized(bytes: &[u8], width: u32, height: u32) -> windows::core::Result<Vec<u8>> {
    if (width, height) == (COVER_WIDTH, COVER_HEIGHT) {
        let rgba = decode_cover(bytes)?;
        return Ok(crate::bc7::encode(&rgba, width as usize, height as usize));
    }
    let rgba = decode_to_rgba(bytes, width, height)?;
    Ok(crate::bc7::encode(&rgba, width as usize, height as usize))
}

/// Um quadrado do meio da imagem, sem esticar: a foto mandada no WhatsApp vem
/// em qualquer proporção e o vetor de ícones é quadrado.
pub fn prepare_square(bytes: &[u8], side: u32) -> windows::core::Result<Vec<u8>> {
    let rgba = unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = factory.CreateStream()?;
        let mut owned = bytes.to_vec();
        stream.InitializeFromMemory(&mut owned)?;
        let decoder = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?;
        let frame = decoder.GetFrame(0)?;
        let (mut w, mut h) = (0u32, 0u32);
        frame.GetSize(&mut w, &mut h)?;
        if w == 0 || h == 0 {
            return Err(windows::core::Error::from(windows::Win32::Foundation::E_INVALIDARG));
        }
        let lado = w.min(h);
        let corte = WICRect { X: ((w - lado) / 2) as i32, Y: ((h - lado) / 2) as i32, Width: lado as i32, Height: lado as i32 };
        let clipper = factory.CreateBitmapClipper()?;
        clipper.Initialize(&frame, &corte)?;
        let scaler = factory.CreateBitmapScaler()?;
        scaler.Initialize(&clipper, side, side, WICBitmapInterpolationModeHighQualityCubic)?;
        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(&scaler, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut pixels = vec![0u8; (side * side * 4) as usize];
        converter.CopyPixels(std::ptr::null(), side * 4, &mut pixels)?;
        pixels
    };
    Ok(crate::bc7::encode(&rgba, side as usize, side as usize))
}

/// Uma capa a partir de qualquer arte, sem esticar nada.
///
/// ARTE HORIZONTAL (o cabeçalho de 460 por 215 que a loja dá quando não há retrato)
/// entrava esticada para 512 por 768. Agora ela é composta numa capa de verdade, e a
/// capa em retrato que a própria loja gerou com borrão também (ver `capa_bonita`).
fn decode_cover(bytes: &[u8]) -> windows::core::Result<Vec<u8>> {
    let (w, h) = image_size(bytes)?;
    // Mais larga que 4:5 não é retrato: esticar para 2:3 deformaria.
    if w * 5 > h * 4 {
        let alta = ((COVER_WIDTH as u64 * h as u64 + w as u64 / 2) / w as u64).clamp(4, COVER_HEIGHT as u64) as u32;
        let arte = decode_to_rgba(bytes, COVER_WIDTH, alta)?;
        let arte = crate::capa_bonita::Arte { rgba: &arte, w: COVER_WIDTH as usize, h: alta as usize };
        return Ok(crate::capa_bonita::compor(&arte));
    }
    let rgba = decode_to_rgba(bytes, COVER_WIDTH, COVER_HEIGHT)?;
    Ok(crate::capa_bonita::consertar(&rgba).unwrap_or(rgba))
}

/// O tamanho da imagem, sem decodificar os pixels.
pub fn image_size(bytes: &[u8]) -> windows::core::Result<(u32, u32)> {
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = factory.CreateStream()?;
        let mut owned = bytes.to_vec();
        stream.InitializeFromMemory(&mut owned)?;
        let decoder = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?;
        let (mut w, mut h) = (0u32, 0u32);
        decoder.GetFrame(0)?.GetSize(&mut w, &mut h)?;
        if w == 0 || h == 0 {
            return Err(windows::core::Error::from(windows::Win32::Foundation::E_INVALIDARG));
        }
        Ok((w, h))
    }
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
pub fn prepare_many<F>(
    sources: &[(String, Vec<u8>)],
    width: u32,
    height: u32,
    mut on_ready: F,
) -> usize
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
                crate::prioridade::abaixo_da_tela();
                // Cada thread tem o próprio COM: é exigência do modelo, e sem
                // isso a criação do decodificador falha na segunda thread.
                init_com();
                loop {
                    let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if index >= sources.len() {
                        break;
                    }
                    if let Ok(blocks) = prepare_sized(&sources[index].1, width, height) {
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
async fn arte_pela_loja(client: &reqwest::Client, urls: &[String]) -> Vec<(String, Vec<u8>)> {
    let ids: Vec<(u32, &String)> = urls.iter().filter_map(|u| crate::steam::appid_da_capa(u).map(|id| (id, u))).collect();
    if ids.is_empty() {
        return Vec::new();
    }
    let numeros: Vec<u32> = ids.iter().map(|(id, _)| *id).collect();
    let resposta = client
        .get("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/")
        .query(&[("input_json", crate::steam::pedido_de_capas(&numeros))])
        .send()
        .await;
    let Ok(resposta) = resposta else { return Vec::new() };
    let Ok(corpo) = resposta.bytes().await else { return Vec::new() };
    let enderecos = crate::steam::enderecos_de_capa(&corpo);
    let mut saida = Vec::new();
    for (id, chave) in ids {
        let Some(endereco) = enderecos.get(&id) else { continue };
        let Ok(arte) = client.get(endereco).send().await else { continue };
        if arte.status().is_success() {
            if let Ok(bytes) = arte.bytes().await {
                saida.push((chave.clone(), bytes.to_vec()));
            }
        }
    }
    saida
}

/// Grava a marca vazia de "não tem arte" com a data de agora.
///
/// GRAVAR VAZIO POR CIMA DE VAZIO NÃO MUDA A DATA no Windows: o Rust abre o que existe e
/// corta no tamanho zero, que já era o dele, e nada foi escrito. As marcas valem pela data
/// (a falta de capa dos Clássicos, a da arte larga e do logotipo, a da capa do PS5ish), então
/// a marca vencida que a loja confirmava de novo continuava vencida para sempre, e cada
/// passada perguntava de novo. A data vai à mão.
///
/// A MARCA TEM TEXTO, e não é mais um arquivo vazio: a vazia é das versões que ainda não
/// perguntavam à loja pelo endereço com hash (ver `steam::artes_da_loja`), e ela deixa de
/// valer sozinha, uma vez. Foi assim que o Phantom Blade Zero ficou sem arte larga, sem
/// fundo e sem logotipo: a marca de 16/12 dizia "a loja não tem", e a loja tinha.
pub(crate) fn marcar_falta(arquivo: &Path) {
    use std::io::Write;
    if let Ok(mut marca) = std::fs::File::create(arquivo) {
        let _ = marca.write_all(MARCA_DE_FALTA);
        let _ = marca.set_modified(std::time::SystemTime::now());
    }
}

/// O que a marca de falta guarda. Não é imagem nenhuma: quem lê a arte do disco confere
/// com `e_marca_de_falta` antes de tratar os bytes como arte.
pub(crate) const MARCA_DE_FALTA: &[u8] = b"tungsten: a loja respondeu que nao tem esta arte\n";

pub(crate) fn e_marca_de_falta(bytes: &[u8]) -> bool {
    bytes == MARCA_DE_FALTA
}

/// Quando o conserto da arte quadrada chegou a este cache (ver `capa_bonita::compor`).
///
/// A ARTE DO XBOX É QUADRADA e saía achatada em 7% para caber na faixa da capa. As capas
/// feitas antes do conserto são refeitas uma vez: a marca nasce na primeira passada desta
/// versão, e a capa de endereço da loja da Microsoft mais velha que ela é baixada de novo.
/// A velha continua valendo até a nova ficar pronta; rede fora, nada muda e a próxima
/// passada tenta de novo.
fn conserto_das_quadradas(raiz: &Path) -> Option<std::time::SystemTime> {
    let marca = raiz.join("xbox-quadradas-1.ok");
    if !marca.exists() {
        std::fs::write(&marca, b"").ok()?;
    }
    std::fs::metadata(&marca).and_then(|m| m.modified()).ok()
}

/// A capa desta chave é da loja da Microsoft e foi feita antes de `desde`?
fn achatada(cache: &Cache, url: &str, desde: std::time::SystemTime) -> bool {
    url.contains("store-images.s-microsoft.com")
        && std::fs::metadata(cache.path_for(url)).and_then(|m| m.modified()).is_ok_and(|feita| feita < desde)
}

pub async fn fetch_and_store<F>(
    urls: &[String],
    cache_root: std::path::PathBuf,
    width: u32,
    height: u32,
    mut on_progress: F,
) -> usize
where
    F: FnMut(usize, usize),
{
    let cache = Cache::sized(cache_root.clone(), (width * height) as usize);
    let conserto = ((width, height) == (COVER_WIDTH, COVER_HEIGHT)).then(|| conserto_das_quadradas(&cache_root)).flatten();
    // Pelo tamanho no disco, sem ler a arte (ver `Cache::has`). O mesmo endereço repetido na
    // lista (duas fontes com a mesma capa) é baixado uma vez só.
    let mut vistos = std::collections::HashSet::new();
    let pending: Vec<&String> = urls
        .iter()
        .filter(|url| !url.is_empty() && vistos.insert(url.as_str()))
        .filter(|url| !cache.has(url) || conserto.is_some_and(|desde| achatada(&cache, url, desde)))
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
        // Capa é para a Biblioteca. O ícone não espera: o do troféu aparece por cima do jogo.
        if (width, height) == (COVER_WIDTH, COVER_HEIGHT) { crate::prioridade::ceder_async().await; }
        let mut downloads = tokio::task::JoinSet::new();
        for url in chunk {
            let client = client.clone();
            let url = (*url).clone();
            downloads.spawn(async move {
                if let Some(imagem) = crate::conquistas_emu::do_disco(&url) {
                    return imagem.map(|b| (url, Some(b)));
                }
                let response = client.get(&url).send().await.ok()?;
                if response.status() == reqwest::StatusCode::NOT_FOUND {
                    return Some((url, None));
                }
                if !response.status().is_success() {
                    return None;
                }
                Some((url, Some(response.bytes().await.ok()?.to_vec())))
            });
        }

        let mut sources: Vec<(String, Vec<u8>)> = Vec::with_capacity(chunk.len());
        let mut sem_arte: Vec<String> = Vec::new();
        while let Some(download) = downloads.join_next().await {
            match download {
                Ok(Some((url, Some(bytes)))) => sources.push((url, bytes)),
                Ok(Some((url, None))) => sem_arte.push(url),
                _ => {}
            }
        }
        /* O ENDEREÇO FIXO NÃO É A ÚNICA CASA DA ARTE. Quem deu 404 pergunta à loja
         * onde ela está; a capa continua guardada com a chave de sempre, que é o
         * que a grade procura. */
        for (url, bytes) in arte_pela_loja(&client, &sem_arte).await {
            sources.push((url, bytes));
        }

        let root = cache_root.clone();
        let encoded = tokio::task::spawn_blocking(move || {
            let cache = Cache::sized(root, (width * height) as usize);
            prepare_many(&sources, width, height, |key, blocks| {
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
/* ------------------------------------------------------------------ */
/* GDeflate: um quarto dos bytes no disco                             */
/* ------------------------------------------------------------------ */

/* MEDIDO E DESCARTADO NESTA MÁQUINA, e o caminho inteiro fica escrito porque
 * noutra ele ganha.
 *
 * A COMPRESSÃO FUNCIONA, e melhor do que eu esperava: 378 MB de capas viram
 * 97 MB, SETENTA E CINCO POR CENTO MENOS. BC7 parecia dado já comprimido e não
 * é — blocos de arte de capa se repetem muito entre vizinhos, que é do que o
 * deflate vive. A volta é byte a byte igual, e o teste em `dstorage.rs` garante
 * isso a cada build. A placa descomprime de verdade, no metacomando: forçar a
 * descompressão para a CPU custa 150 ms contra 110 da placa.
 *
 * E MESMO ASSIM PERDE, 1009 capas:
 *
 *     BC7 cru,   DirectStorage ....  63 ms
 *     GDeflate,  descompressão na placa .. 110 ms
 *     GDeflate,  descompressão na CPU ... 150 ms
 *     GDeflate,  sem DirectStorage ..... 1068 ms
 *
 * A RAZÃO É O DISCO SER RÁPIDO DEMAIS PARA COMPENSAR. Este NVMe entrega os
 * 387 MB em 63 ms, quase 6 GB/s. Ler 97 MB em vez de 387 economiza no máximo
 * uns 47 ms de disco, e descomprimir 387 MB de saída custa mais que isso. O
 * GDeflate paga quando o disco é o gargalo; aqui o descompressor é mais lento
 * que o disco.
 *
 * ONDE ELE GANHARIA, e é por isso que o código fica: num SSD SATA a 550 MB/s os
 * mesmos 387 MB levariam 700 ms e os 97 MB levariam 180. Aí os 47 ms viram 520.
 * Num disco mecânico a diferença é maior ainda. `--recomprimir` e
 * `--descomprimir` trocam o cache de forma nos dois sentidos, e a leitura
 * aceita as duas sem configuração nenhuma.
 *
 * POR PADRÃO O DISCO GUARDA CRU, que é o que ganhou na máquina onde isto roda.
 *
 * UM CODEC SÓ PARA O PROCESSO, atrás de um cadeado: criar um por chamada
 * recarregaria a DLL toda vez. O cadeado serializa a compressão, e pode: ela
 * acontece quando a capa chega da rede, numa thread de fundo, e nunca no
 * caminho de abertura. */

/// Se há alguma arte comprimida (`.bc7g`) na pasta. Só `--recomprimir` grava
/// assim; o normal é cru, e aí o DirectStorage não precisa descomprimir nada.
pub fn has_packed(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|e| e.path().extension().is_some_and(|x| x == "bc7g"))
    })
}

/// Se as capas novas vão comprimidas para o disco. Falso pela medida acima.
const GRAVAR_COMPRIMIDO: bool = false;
fn codec() -> Option<&'static std::sync::Mutex<crate::dstorage::Codec>> {
    static CODEC: std::sync::OnceLock<Option<std::sync::Mutex<crate::dstorage::Codec>>> =
        std::sync::OnceLock::new();
    CODEC
        .get_or_init(|| crate::dstorage::Codec::new().map(std::sync::Mutex::new))
        .as_ref()
}

/// Comprime, ou `None` quando a compressão está desligada ou não há codec — e
/// aí a capa vai crua para o disco, que é o padrão medido.
fn pack(blocks: &[u8]) -> Option<Vec<u8>> {
    GRAVAR_COMPRIMIDO.then_some(())?;
    pack_forced(blocks)
}

/// Comprime independente do padrão. É o que `--recomprimir` usa.
fn pack_forced(blocks: &[u8]) -> Option<Vec<u8>> {
    codec()?.lock().ok()?.compress(blocks)
}

/// Lê uma capa de qualquer uma das duas formas, decidindo pela extensão.
///
/// É o caminho de quem lê pela CPU. O caminho com DirectStorage nunca passa
/// por aqui: lá a placa descomprime, e nenhum byte comprimido toca a memória
/// principal.
pub fn read_any(path: &Path, item_bytes: usize) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path).ok()?;
    if path.extension().is_some_and(|e| e == "bc7g") {
        let mut out = vec![0u8; item_bytes];
        return codec()?
            .lock()
            .ok()?
            .decompress(&bytes, &mut out)
            .then_some(out);
    }
    (bytes.len() == item_bytes).then_some(bytes)
}

/// Reescreve uma capa crua como comprimida, devolvendo o tamanho novo.
///
/// CONFERE A VOLTA ANTES DE APAGAR O ORIGINAL. Comprimir e acreditar seria
/// trocar arte por bytes que ninguém verificou, e um defeito no codec
/// apareceria como capa embaralhada meses depois. Descomprimir de volta e
/// comparar custa microssegundos numa operação que acontece uma vez.
pub fn repack_file(path: &Path, raw: &[u8]) -> Option<usize> {
    let packed = pack_forced(raw)?;

    let mut check = vec![0u8; raw.len()];
    if !codec()?.lock().ok()?.decompress(&packed, &mut check) || check != raw {
        return None;
    }

    let destination = path.with_extension("bc7g");
    let temporary = path.with_extension("parcial");
    std::fs::write(&temporary, &packed).ok()?;
    std::fs::rename(&temporary, &destination).ok()?;
    // Só agora, com a comprimida gravada e conferida, a crua pode sair.
    std::fs::remove_file(path).ok()?;
    Some(packed.len())
}

/// O caminho de volta: reescreve uma capa comprimida como crua.
///
/// Existe pelo mesmo motivo que a ida — para que a escolha entre as duas formas
/// seja medível nesta máquina, e não herdada de uma medição feita noutra.
pub fn unpack_file(path: &Path, item_bytes: usize) -> Option<usize> {
    let raw = read_any(path, item_bytes)?;
    if raw.len() != item_bytes {
        return None;
    }
    let destination = path.with_extension("bc7");
    let temporary = path.with_extension("parcial");
    std::fs::write(&temporary, &raw).ok()?;
    std::fs::rename(&temporary, &destination).ok()?;
    std::fs::remove_file(path).ok()?;
    Some(raw.len())
}

pub struct Cache {
    root: PathBuf,
    /// Quantos bytes uma arte tem depois do BC7, para este cache.
    ///
    /// O CACHE PRECISA SABER O TAMANHO porque é assim que ele rejeita lixo:
    /// arquivo com tamanho errado é escrita interrompida ou sobra de outra
    /// versão, e devolvê-lo desenharia ruído. Com dois tamanhos convivendo — a
    /// capa e o ícone de conquista — a constante única deixou de servir, e um
    /// ícone lido pela régua da capa passaria a ser "lixo" o tempo todo.
    item_bytes: usize,
}

impl Cache {
    /// O cache das capas.
    pub fn open() -> Self {
        Self::sized(Self::home().join("capas"), COVER_BYTES)
    }

    /// O cache dos ícones de conquista, ao lado do das capas.
    ///
    /// PASTA SEPARADA e não a mesma: os dois guardam BC7 com nome derivado do
    /// endereço, e misturá-los faria a varredura das capas encontrar ícones e
    /// tentar subi-los como se fossem 512 por 768.
    pub fn icons() -> Self {
        Self::sized(Self::home().join("conquistas"), ICON_BYTES)
    }

    fn home() -> PathBuf {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("Vitrine")
    }

    /// O mesmo cache, aberto por caminho já conhecido.
    ///
    /// Serve para atravessar fronteira de thread sem consultar o ambiente de
    /// novo: quem move o trabalho para outra thread leva o caminho junto.
    pub fn at(root: PathBuf) -> Self {
        Self::sized(root, COVER_BYTES)
    }

    /// Por caminho e tamanho, que é o que as duas formas acima chamam.
    pub fn sized(root: PathBuf, item_bytes: usize) -> Self {
        let _ = std::fs::create_dir_all(&root);
        Self { root, item_bytes }
    }

    /// Quantos bytes uma arte tem neste cache.
    pub fn item_bytes(&self) -> usize {
        self.item_bytes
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

    /// O mesmo nome com a extensão comprimida.
    fn path_for_packed(&self, key: &str) -> PathBuf {
        self.root.join(format!("{}.bc7g", Self::file_name(key)))
    }

    /// A arte desta chave está no disco? Sem ler os bytes.
    pub fn get_exists(&self, key: &str) -> bool {
        self.path_for_packed(key).exists() || self.path_for(key).exists()
    }

    /// A arte desta chave está pronta para ser usada: a comprimida existe, ou a crua tem o
    /// tamanho de uma arte deste cache. Sem ler os bytes.
    ///
    /// LER PARA SABER SE EXISTE custava o arquivo inteiro. Conferir o catálogo, com 76 mil
    /// capas no disco, lia 30 GB (23 segundos de disco no talo, com a fila de comandos das
    /// fontes parada), e a conferência volta a cada 25 capas que a busca na loja acha. O
    /// tamanho diz o mesmo que o `get` dizia: arquivo pela metade ou de outra versão é lixo.
    pub fn has(&self, key: &str) -> bool {
        self.path_for_packed(key).is_file()
            || std::fs::metadata(self.path_for(key)).is_ok_and(|m| m.len() == self.item_bytes as u64)
    }

    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        let packed = self.path_for_packed(key);
        if packed.exists() {
            return read_any(&packed, self.item_bytes);
        }
        let blocks = std::fs::read(self.path_for(key)).ok()?;
        // Tamanho errado é cache de outra versão ou escrita interrompida;
        // descartar é mais barato que desenhar lixo.
        (blocks.len() == self.item_bytes).then_some(blocks)
    }

    /// Grava primeiro num nome temporário e só então renomeia.
    ///
    /// A renomeação é atômica no sistema de arquivos, então nunca existe um
    /// arquivo com o nome final e conteúdo pela metade. Sem isso, uma queda no
    /// meio da escrita deixaria uma capa corrompida que o `get` aceitaria por
    /// ter o tamanho certo.
    /// GRAVA COMPRIMIDO quando o GDeflate está disponível, e cru quando não.
    ///
    /// A escolha é de escrita e acontece uma vez por capa, quando ela chega da
    /// rede. Quem paga é um trabalhador de fundo; quem recebe é toda abertura
    /// do programa daí em diante, lendo um quarto dos bytes.
    pub fn put(&self, key: &str, blocks: &[u8]) -> std::io::Result<()> {
        if let Some(packed) = pack(blocks) {
            let final_path = self.path_for_packed(key);
            let temporary = final_path.with_extension("parcial");
            std::fs::write(&temporary, &packed)?;
            std::fs::rename(&temporary, &final_path)?;
            /* A versão crua da mesma capa, se existir de uma abertura antiga,
             * some agora: duas cópias da mesma arte dariam duas fatias na
             * grade, e a mesma capa apareceria duas vezes. */
            let _ = std::fs::remove_file(self.path_for(key));
            return Ok(());
        }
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
    /// As duas extensões entram: `bc7` cru e `bc7g` comprimido com GDeflate.
    ///
    /// UMA CAPA SÓ PODE APARECER UMA VEZ. Se as duas formas do mesmo nome
    /// existirem — o que acontece na primeira abertura depois de a compressão
    /// entrar, antes de a antiga ser apagada — fica a comprimida. Duas fatias
    /// para a mesma arte seriam a mesma capa duas vezes na grade.
    pub fn files(&self) -> Vec<PathBuf> {
        let out: Vec<PathBuf> = std::fs::read_dir(&self.root)
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .filter(|path| {
                        path.extension()
                            .is_some_and(|e| e == "bc7" || e == "bc7g")
                    })
                    .collect()
            })
            .unwrap_or_default();

        /* Ordenar por nome sem extensão e, dentro do mesmo nome, pôr a
         * comprimida antes — assim o `dedup_by` abaixo guarda a certa.
         *
         * A CHAVE É CALCULADA UMA VEZ POR ARQUIVO, e não dentro do comparador.
         * Calculá-la lá dentro parece igual e não é: `sort_by` chama o
         * comparador umas dez mil vezes para mil arquivos, e cada chamada
         * alocava dois nomes. Custou cinquenta milissegundos na residência —
         * quase tanto quanto ler os 387 MB — e não aparecia em lugar nenhum
         * porque estava escondido dentro de uma ordenação. */
        let mut keyed: Vec<(String, bool, PathBuf)> = out
            .into_iter()
            .filter_map(|path| {
                let stem = path.file_stem()?.to_str()?.to_string();
                let raw = path.extension().is_some_and(|e| e == "bc7");
                Some((stem, raw, path))
            })
            .collect();
        keyed.sort_unstable_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
        keyed.dedup_by(|a, b| a.0 == b.0);
        keyed.into_iter().map(|(_, _, path)| path).collect()
    }

    /// AS DUAS EXTENSÕES, como em `files`. Contar só uma delas fez o vetor de
    /// texturas ser dimensionado no mínimo enquanto o disco tinha mil capas, e
    /// o sintoma foi uma medição que parecia ótima porque media um quarto do
    /// trabalho. Este número e o de `files` têm que andar juntos.
    pub fn len(&self) -> usize {
        self.files().len()
    }

    /// Quantas capas há, parando de contar em `teto`.
    ///
    /// A ABERTURA SÓ PRECISA SABER SE CABEM NA PLACA. O `len` lista, ordena e compara a pasta
    /// inteira: com 87 mil capas, medido, 730 ms na primeira vez (80 com a pasta já em memória),
    /// na thread que desenha. Aqui são as primeiras centenas de nomes e mais nada.
    pub fn ate(&self, teto: usize) -> usize {
        std::fs::read_dir(&self.root).map_or(0, |entradas| {
            entradas.flatten().filter(|e| Path::new(&e.file_name()).extension().is_some_and(|x| x == "bc7" || x == "bc7g")).take(teto).count()
        })
    }

    pub fn is_empty(&self) -> bool {
        self.ate(1) == 0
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
pub(crate) fn test_bitmap(w: u32, h: u32) -> Vec<u8> {
    // BGR24 top-down fixture: red back, green front. BMP bytes are deliberately
    // independent of a filename/decoder extension.
    let stride = (w * 3 + 3) & !3;
    let mut bytes = vec![0u8; (54 + stride * h) as usize];
    bytes[..2].copy_from_slice(b"BM");
    bytes[2..6].copy_from_slice(&(54 + stride * h).to_le_bytes());
    bytes[10..14].copy_from_slice(&54u32.to_le_bytes());
    bytes[14..18].copy_from_slice(&40u32.to_le_bytes());
    bytes[18..22].copy_from_slice(&w.to_le_bytes());
    bytes[22..26].copy_from_slice(&(-(h as i32)).to_le_bytes());
    bytes[26..28].copy_from_slice(&1u16.to_le_bytes());
    bytes[28..30].copy_from_slice(&24u16.to_le_bytes());
    for y in 0..h { for x in 0..w {
        let at = (54 + y * stride + x * 3) as usize;
        bytes[at + if x < w * 52 / 100 { 2 } else { 1 }] = 255;
    }}
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fitted_art_preserves_shape_and_xbox_front() {
        let _com = ImageCom::new();
        let bytes = test_bitmap(900, 600);
        let rgba = decode_fitted(&bytes, 512, 768, true).unwrap();
        assert_eq!(rgba.len(), COVER_BYTES * 4);
        let center = (384 * 512 + 256) * 4;
        assert_eq!(&rgba[center..center + 4], &[0, 255, 0, 255]);
        assert_eq!(&rgba[..4], &[12, 18, 30, 255]); // padded, never stretched
        assert!(rgba.chunks_exact(4).all(|p| p[0] < 20)); // no back/spine left
        let rgba = decode_fitted(&bytes, 512, 768, false).unwrap();
        assert_eq!(&rgba[center-400..center-396], &[255, 0, 0, 255]);
        assert_eq!(fitted_size(320, 176, 512, 768), (512, 282));
        assert_eq!(fitted_size(600, 900, 512, 768), (512, 768));
    }

    #[test]
    fn fitted_art_rejects_bombs_and_corrupt_images() {
        let _com = ImageCom::new();
        assert!(decode_fitted(b"not an image", 512, 768, false).is_err());
        assert!(decode_fitted(&vec![0; 8 * 1024 * 1024 + 1], 512, 768, false).is_err());
        let mut bmp = test_bitmap(4, 4); bmp[18..22].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode_fitted(&bmp, 512, 768, false).is_err());
        assert!(decode_fitted(&test_bitmap(4,4), 0, 768, false).is_err());
    }

    #[test]
    fn nome_do_arquivo_e_estavel_e_distinto() {
        let cache = Cache {
            item_bytes: COVER_BYTES,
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
        let cache = Cache { root: dir.clone(), item_bytes: COVER_BYTES };

        cache.put("chave", &vec![0u8; 32]).unwrap();
        assert!(
            cache.get("chave").is_none(),
            "aceitou um arquivo que nao tem o tamanho de uma capa"
        );

        cache.put("chave", &vec![0u8; COVER_BYTES]).unwrap();
        assert!(cache.get("chave").is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn pasta_de_teste(nome: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vitrine-teste-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Um servidor que responde a mesma imagem a qualquer pedido e anota o caminho pedido.
    fn servidor_de_imagem(corpo: Vec<u8>) -> (u16, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        use std::io::{Read, Write};
        let ouvinte = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        let pedidos = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let anota = pedidos.clone();
        std::thread::spawn(move || {
            for conexao in ouvinte.incoming() {
                let Ok(mut c) = conexao else { continue };
                let mut buf = [0u8; 4096];
                let n = c.read(&mut buf).unwrap_or(0);
                let pedido = String::from_utf8_lossy(&buf[..n]).to_string();
                anota.lock().unwrap().push(pedido.split_whitespace().nth(1).unwrap_or("").to_string());
                let _ = c.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", corpo.len()).as_bytes());
                let _ = c.write_all(&corpo);
            }
        });
        (porta, pedidos)
    }

    fn baixar_capas(urls: &[String], raiz: &Path) -> usize {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(fetch_and_store(urls, raiz.to_path_buf(), COVER_WIDTH, COVER_HEIGHT, |_, _| {}))
    }

    #[test]
    fn saber_se_a_capa_existe_nao_le_o_arquivo() {
        let dir = pasta_de_teste("capas-has");
        let cache = Cache::sized(dir.clone(), COVER_BYTES);
        assert!(!cache.has("nenhuma"));
        cache.put("pela-metade", &vec![0u8; COVER_BYTES / 2]).unwrap();
        assert!(!cache.has("pela-metade"), "arquivo pela metade não é capa");
        cache.put("inteira", &vec![0u8; COVER_BYTES]).unwrap();
        assert!(cache.has("inteira"));
        // A comprimida conta sem ser aberta.
        std::fs::write(cache.path_for_packed("comprimida"), b"qualquer").unwrap();
        assert!(cache.has("comprimida"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_passada_so_baixa_o_que_falta_e_uma_vez_cada() {
        let _com = ImageCom::new();
        let dir = pasta_de_teste("capas-passada");
        let (porta, pedidos) = servidor_de_imagem(test_bitmap(600, 900));
        let url = |nome: &str| format!("http://127.0.0.1:{porta}/{nome}");
        let cache = Cache::sized(dir.clone(), COVER_BYTES);
        cache.put(&url("pronta"), &vec![7u8; COVER_BYTES]).unwrap();
        cache.put(&url("cortada"), &vec![7u8; 100]).unwrap();
        let lista = vec![url("pronta"), url("cortada"), url("nova"), url("nova"), String::new()];
        assert_eq!(baixar_capas(&lista, &dir), 2);
        let mut vistos = pedidos.lock().unwrap().clone();
        vistos.sort();
        assert_eq!(vistos, ["/cortada", "/nova"], "a pronta não é pedida e a repetida vai uma vez");
        assert!(cache.has(&url("cortada")) && cache.has(&url("nova")));
        assert_eq!(cache.get(&url("pronta")).unwrap(), vec![7u8; COVER_BYTES], "a pronta ficou como estava");
        // A segunda passada não pede nada.
        assert_eq!(baixar_capas(&lista, &dir), 0);
        assert_eq!(pedidos.lock().unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_capa_quadrada_da_microsoft_de_antes_do_conserto_e_refeita_uma_vez() {
        let _com = ImageCom::new();
        let dir = pasta_de_teste("capas-quadradas");
        let (porta, pedidos) = servidor_de_imagem(test_bitmap(500, 500));
        let xbox = format!("http://127.0.0.1:{porta}/store-images.s-microsoft.com/image/apps.1");
        let steam = format!("http://127.0.0.1:{porta}/steam/library_600x900.jpg");
        let cache = Cache::sized(dir.clone(), COVER_BYTES);
        for chave in [&xbox, &steam] {
            cache.put(chave, &vec![1u8; COVER_BYTES]).unwrap();
            let ontem = std::time::SystemTime::now() - std::time::Duration::from_secs(86_400);
            std::fs::File::options().write(true).open(cache.path_for(chave)).unwrap().set_modified(ontem).unwrap();
        }
        let lista = vec![xbox.clone(), steam.clone()];
        assert_eq!(baixar_capas(&lista, &dir), 1, "só a da Microsoft é refeita");
        assert_eq!(pedidos.lock().unwrap().as_slice(), ["/store-images.s-microsoft.com/image/apps.1"]);
        assert_ne!(cache.get(&xbox).unwrap(), vec![1u8; COVER_BYTES], "a velha foi trocada pela nova");
        assert_eq!(baixar_capas(&lista, &dir), 0, "refeita, não volta a ser pedida");
        assert_eq!(pedidos.lock().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// O Nexus manda a miniatura em WebP, com `.png` no nome: `cargo test -- --ignored miniatura_do_nexus`.
    #[test]
    #[ignore = "usa a internet"]
    fn miniatura_do_nexus_ao_vivo() {
        let _com = ImageCom::new();
        let dir = pasta_de_teste("capas-nexus");
        let lista: Vec<String> = ["310/310-1546528102-726872281.png", "332/332-1552870910-1630737852.png", "28-4-1466246391.jpg"].iter()
            .map(|a| format!("https://staticdelivery.nexusmods.com/mods/1392/images/thumbnails/{a}")).collect();
        assert_eq!(baixar_capas(&lista, &dir), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
