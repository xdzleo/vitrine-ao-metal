//! O vetor de capas na memória de vídeo, e como ele cresce sem reabrir nada.
//!
//! O PROBLEMA: na primeira execução o cache está vazio. As capas chegam ao
//! longo de minutos, conforme o download e a compressão terminam. Um vetor de
//! texturas dimensionado na abertura estaria vazio para sempre, e a arte só
//! apareceria na próxima vez que o programa abrisse.
//!
//! A SOLUÇÃO, EM DUAS PARTES:
//!
//! 1. **Subir fatia por fatia.** Uma capa pronta é copiada para a sua posição
//!    no vetor na mesma lista de comandos do quadro seguinte. Não há
//!    reconstrução, não há pausa, e a arte aparece no quadro seguinte ao da
//!    compressão.
//!
//! 2. **Crescer quando a biblioteca é maior que o vetor.** Só acontece uma vez,
//!    quando a conta do Xbox informa quantos títulos existem. Crescer significa
//!    criar um vetor novo e copiar as fatias já residentes, o que é um custo de
//!    uma vez em algo que já está mostrando barra de progresso.
//!
//! QUANTAS POR QUADRO: quatro. O laço espera a placa terminar ao fim de todo
//! quadro, então uma região de envio de quatro fatias nunca é sobrescrita
//! enquanto está sendo lida. Quatro por quadro a 360 quadros por segundo são
//! mil e quatrocentas capas por segundo — o download nunca chega perto disso, e
//! o teto existe só para nenhuma rajada estourar o orçamento de um quadro.
//!
//! QUANDO HÁ MAIS CAPAS NO DISCO QUE VAGAS NA PLACA, que é o normal com fontes
//! grandes: a placa guarda só o que está perto da tela. Quem aparece pede a capa
//! (`pedir`), e a vaga vem de quem está há mais tempo sem aparecer. Antes o vetor
//! enchia na ordem dos arquivos e parava: com 5.300 capas no disco, mais de 3.000
//! nunca eram desenhadas, e quais dependia só do nome do arquivo.
//!
//! O DISCO NÃO ENTRA NO QUADRO: quem lê é uma thread só dela (`Leitor`), que dorme
//! quando não há pedido. O laço de desenho só copia o que já está na memória. Um disco
//! ocupado atrasa uma capa, que entra com o degradê e aparece aos poucos; ler dentro do
//! quadro atrasava a rolagem inteira.

#![allow(dead_code)]

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Condvar, Mutex};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use crate::covers;

/// Fatias enviadas por quadro. Ver a nota no topo do arquivo.
const UPLOADS_PER_FRAME: usize = 4;
/// Ícones são 16 KB: dezesseis por quadro ainda é menos que uma capa, e as
/// conquistas de uma ficha chegam todas no primeiro quadro.
const ICONES_POR_QUADRO: usize = 16;
/// Capacidade mínima. Reservar para menos que isto obrigaria a crescer logo na
/// primeira sincronização de qualquer conta com jogos.
const MIN_CAPACITY: u32 = 256;
/// O teto do Direct3D 12 para um vetor de texturas
/// (`D3D12_REQ_TEXTURE2D_ARRAY_AXIS_DIMENSION`). Pedir mais faz a criação do
/// recurso falhar com "parâmetro incorreto" — e esse erro derrubava o app
/// inteiro quando uma fonte grande trazia mais de 2048 capas para o cache.
/// Cheio, o vetor só para de atribuir fatias: o resto desenha o degradê.
pub const MAX_SLICES: u32 = 2048;

/// Quantas fatias pedir de fato.
pub fn capped(wanted: u32) -> u32 {
    wanted.min(MAX_SLICES)
}

/// Vagas para capas: 256 de 512 por 768 são 100 MB na placa. A tela mostra no máximo 45
/// de cada vez, a janela do que está perto dela é de 108 e o leitor traz centenas por
/// segundo, então mais que isso é memória de vídeo sem uso.
pub const VAGAS_DE_CAPAS: u32 = 256;
/// Capas lidas e ainda não copiadas para a placa: 3 MB de memória no pior caso. Cheio,
/// o leitor espera, e é assim que uma rolagem longa não enche a RAM.
const LIDAS_EM_ESPERA: usize = 8;

/// Quantas sobem por quadro: ícones são pequenos e vão muitos de uma vez.
fn por_quadro(item_bytes: usize) -> usize {
    if item_bytes <= 64 * 1024 { ICONES_POR_QUADRO } else { UPLOADS_PER_FRAME }
}

/// A vaga de quem está há mais tempo sem aparecer. Quem apareceu neste ciclo não sai.
fn vaga_mais_antiga(usado: &[u64], ciclo: u64) -> Option<usize> {
    usado
        .iter()
        .enumerate()
        .filter(|(_, u)| **u < ciclo)
        .min_by_key(|(_, u)| **u)
        .map(|(i, _)| i)
}

/// A thread que lê capas do disco. Ver a nota no topo do arquivo.
struct Leitor {
    fila: Arc<(Mutex<VecDeque<String>>, Condvar)>,
    /// O nome da capa e os blocos dela; sem blocos, é porque não existe no disco.
    prontas: mpsc::Receiver<(String, Option<Vec<u8>>)>,
    /// Os buffers de volta para o leitor: abrir espaço novo a cada capa zeraria 393 KB.
    sobras: mpsc::Sender<Vec<u8>>,
}

impl Leitor {
    fn ligar(raiz: PathBuf, item_bytes: usize) -> Option<Self> {
        let fila: Arc<(Mutex<VecDeque<String>>, Condvar)> = Arc::default();
        let (entrega, prontas) = mpsc::sync_channel(LIDAS_EM_ESPERA);
        let (sobras, devolvidas) = mpsc::channel::<Vec<u8>>();
        let dela = fila.clone();
        std::thread::Builder::new()
            .name("vitrine-capas".into())
            .spawn(move || loop {
                let nome = {
                    let (pedidos, chegou) = &*dela;
                    let mut pedidos = pedidos.lock().unwrap_or_else(|e| e.into_inner());
                    loop {
                        if let Some(nome) = pedidos.pop_front() {
                            break nome;
                        }
                        pedidos = chegou.wait(pedidos).unwrap_or_else(|e| e.into_inner());
                    }
                };
                let buffer = devolvidas.try_recv().unwrap_or_default();
                let blocos = ler_capa(&raiz, &nome, item_bytes, buffer);
                if entrega.send((nome, blocos)).is_err() {
                    return;
                }
            })
            .ok()?;
        Some(Self { fila, prontas, sobras })
    }
}

/// Uma capa do disco, comprimida ou não. Reaproveita `buffer` no caso comum.
fn ler_capa(raiz: &Path, nome: &str, item_bytes: usize, mut buffer: Vec<u8>) -> Option<Vec<u8>> {
    use std::io::Read;
    if let Ok(mut arquivo) = std::fs::File::open(raiz.join(format!("{nome}.bc7"))) {
        if arquivo.metadata().ok()?.len() != item_bytes as u64 {
            return None;
        }
        buffer.resize(item_bytes, 0);
        arquivo.read_exact(&mut buffer).ok()?;
        return Some(buffer);
    }
    covers::read_any(&raiz.join(format!("{nome}.bc7g")), item_bytes)
}

pub struct CoverArray {
    texture: Option<ID3D12Resource>,
    upload: ID3D12Resource,
    upload_ptr: *mut u8,
    capacity: u32,
    /// Nome do arquivo de cache até a fatia onde ele foi parar.
    resident: HashMap<String, i32>,
    next_slice: u32,
    /// A largura, a altura e o tamanho em bytes de uma arte deste vetor.
    ///
    /// GUARDADOS EM VEZ DE CONSTANTES porque existem dois vetores agora: o das
    /// capas, em 512 por 768, e o dos icones de conquista, em 128 por 128. A
    /// maquinaria e a mesma; so o tamanho muda.
    width: u32,
    height: u32,
    item_bytes: usize,
    /// Capas prontas no disco esperando lugar no vetor.
    queued: Vec<(String, PathBuf)>,
    descriptor: D3D12_CPU_DESCRIPTOR_HANDLE,
    /// O máximo que `grow_to` pode pedir.
    limite: u32,
    /// Quem lê do disco; só o vetor das capas tem. Os outros usam `queued`.
    leitor: Option<Leitor>,
    /// Pedidos feitos ao leitor e ainda não respondidos.
    esperando: usize,
    /// O leitor já disse que não existem. Só `arte_nova` volta a perguntar.
    ausentes: HashSet<String>,
    /// Capas refeitas no disco: a fatia da versão velha, que fica na tela até a nova subir.
    velhas: HashMap<String, i32>,
    /// A versão velha e a nova de cada capa que acabou de ser trocada.
    trocadas: Vec<(i32, i32)>,
    /// Ícones e arte da ficha: cada lote é um ciclo, e cheio sai o mais antigo. As capas
    /// da grade não: lá quem diz o que está em uso é a tela (`novo_ciclo`, `usar`).
    rodizio: bool,
    /// Em que ciclo cada fatia apareceu pela última vez.
    usado: Vec<u64>,
    ciclo: u64,
    /// Fatias que trocaram de dono: quem apontava para elas precisa soltar.
    tomadas: Vec<i32>,
}

impl CoverArray {
    /// Cria o vetor e a região de envio.
    ///
    /// O descritor é gravado numa posição fixa do monte, e reescrevê-lo é o que
    /// faz o shader passar a enxergar o vetor novo depois de um crescimento —
    /// sem tocar na assinatura raiz nem no pipeline.
    pub unsafe fn new(
        device: &ID3D12Device,
        descriptor: D3D12_CPU_DESCRIPTOR_HANDLE,
        wanted: u32,
    ) -> windows::core::Result<Self> {
        let mut array = Self::sized(
            device,
            descriptor,
            wanted.min(VAGAS_DE_CAPAS),
            covers::COVER_WIDTH,
            covers::COVER_HEIGHT,
        )?;
        array.limite = VAGAS_DE_CAPAS;
        array.rodizio = false;
        Ok(array)
    }

    /// O mesmo vetor, num tamanho de arte qualquer.
    ///
    /// É o que permite o vetor dos ícones de conquista existir sem uma segunda
    /// cópia de tudo isto — a residência, o envio por quadro, o crescimento e o
    /// caminho por DirectStorage são idênticos; só a dimensão muda.
    pub unsafe fn sized(
        device: &ID3D12Device,
        descriptor: D3D12_CPU_DESCRIPTOR_HANDLE,
        wanted: u32,
        width: u32,
        height: u32,
    ) -> windows::core::Result<Self> {
        Self::fixed(device, descriptor, wanted.max(MIN_CAPACITY), width, height)
    }

    /// Arte de interface tem uma única fatia; não reserva 256 wallpapers.
    pub unsafe fn fixed(
        device: &ID3D12Device, descriptor: D3D12_CPU_DESCRIPTOR_HANDLE,
        capacity: u32, width: u32, height: u32,
    ) -> windows::core::Result<Self> {
        let capacity = capped(capacity.max(1));
        let item_bytes = (width * height) as usize;

        let upload =
            crate::create_upload_buffer(device, (por_quadro(item_bytes) * item_bytes) as u64)?;
        let mut mapped = std::ptr::null_mut();
        upload.Map(0, None, Some(&mut mapped))?;

        let mut array = Self {
            texture: None,
            upload,
            upload_ptr: mapped as *mut u8,
            capacity,
            width,
            height,
            item_bytes,
            resident: HashMap::new(),
            next_slice: 0,
            queued: Vec::new(),
            descriptor,
            limite: MAX_SLICES,
            leitor: None,
            esperando: 0,
            ausentes: HashSet::new(),
            velhas: HashMap::new(),
            trocadas: Vec::new(),
            rodizio: true,
            usado: Vec::new(),
            ciclo: 1,
            tomadas: Vec::new(),
        };
        array.create_texture(device, capacity)?;
        Ok(array)
    }

    unsafe fn create_texture(
        &mut self,
        device: &ID3D12Device,
        capacity: u32,
    ) -> windows::core::Result<()> {
        let mut texture: Option<ID3D12Resource> = None;
        device.CreateCommittedResource(
            &D3D12_HEAP_PROPERTIES {
                Type: D3D12_HEAP_TYPE_DEFAULT,
                ..Default::default()
            },
            D3D12_HEAP_FLAG_NONE,
            &D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: self.width as u64,
                Height: self.height,
                DepthOrArraySize: capacity as u16,
                MipLevels: 1,
                Format: DXGI_FORMAT_BC7_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
                ..Default::default()
            },
            /* NASCE EM COMUM, e não já pronto para leitura, por causa do
             * DirectStorage: ele exige o recurso nesse estado para escrever
             * nele. O caminho normal não se importa, porque a primeira barreira
             * dele parte de comum do mesmo jeito. Depois da residência inicial
             * o recurso vive em "pronto para leitura" e as cópias por quadro
             * transitam de lá e voltam. */
            D3D12_RESOURCE_STATE_COMMON,
            None,
            &mut texture,
        )?;

        device.CreateShaderResourceView(
            texture.as_ref(),
            Some(&D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_BC7_UNORM,
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2DARRAY,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2DArray: D3D12_TEX2D_ARRAY_SRV {
                        MipLevels: 1,
                        ArraySize: capacity,
                        ..Default::default()
                    },
                },
            }),
            self.descriptor,
        );

        self.texture = texture;
        self.capacity = capacity;
        self.usado = vec![0; capacity as usize];
        Ok(())
    }

    pub fn capacity(&self) -> u32 {
        self.capacity
    }

    /// Esquece tudo o que está residente e na fila. Para o vetor de uma
    /// fatia só (a arte da ficha), é o que deixa a arte do próximo jogo subir
    /// no lugar da anterior. A textura fica; só o mapa recomeça.
    pub fn forget(&mut self) {
        self.resident.clear();
        self.queued.clear();
        self.next_slice = 0;
    }

    pub fn resident_count(&self) -> usize {
        self.resident.len()
    }

    pub fn pending(&self) -> usize {
        self.queued.len() + self.esperando
    }

    /// A tela mudou: começa a contar de novo quem está nela. Os pedidos antigos saem:
    /// numa rolagem rápida, seriam capas de fileiras que já foram embora, na frente
    /// das que estão chegando.
    pub fn novo_ciclo(&mut self) {
        self.ciclo += 1;
        if let Some(leitor) = &self.leitor {
            let mut fila = leitor.fila.0.lock().unwrap_or_else(|e| e.into_inner());
            self.esperando = self.esperando.saturating_sub(fila.len());
            fila.clear();
        }
    }

    /// Daqui em diante as capas pedidas vêm do disco por uma thread própria.
    pub fn ler_em_segundo_plano(&mut self, cache: &covers::Cache) {
        self.leitor = Leitor::ligar(cache.root().to_path_buf(), self.item_bytes);
    }

    /// Chegou arte no disco: quem não existia pode existir agora.
    pub fn arte_nova(&mut self) {
        self.ausentes.clear();
    }

    /// A capa deste nome foi refeita no disco. Se ela está na placa, a versão nova é lida
    /// e a velha continua desenhada até lá; fora da placa, a próxima leitura já é a nova.
    pub fn trocar(&mut self, stem: String) {
        let Some(velha) = self.resident.remove(&stem) else { return };
        // Nem a vaga mais antiga do ciclo: a velha não sai antes de a nova chegar.
        if let Some(u) = self.usado.get_mut(velha as usize) {
            *u = u64::MAX;
        }
        if let Some(leitor) = &self.leitor {
            leitor.fila.0.lock().unwrap_or_else(|e| e.into_inner()).push_back(stem.clone());
            leitor.fila.1.notify_one();
            self.esperando += 1;
        }
        self.velhas.insert(stem, velha);
    }

    /// A fatia velha e a nova de cada capa refeita que subiu desde a última vez.
    pub fn trocadas(&mut self) -> Vec<(i32, i32)> {
        std::mem::take(&mut self.trocadas)
    }

    /// Esta fatia está na tela ou perto dela.
    pub fn usar(&mut self, slice: i32) {
        if let Some(u) = self.usado.get_mut(slice as usize) {
            *u = self.ciclo;
        }
    }

    /// A tela precisa desta capa. Devolve a fatia, se já está na placa; senão, pede ao
    /// leitor e devolve -1. Não custa ida ao disco nenhuma aqui.
    pub fn pedir(&mut self, key: &str) -> i32 {
        let stem = covers::Cache::file_name(key);
        if let Some(slice) = self.resident.get(&stem).copied() {
            self.usar(slice);
            return slice;
        }
        if self.ausentes.contains(&stem) {
            return -1;
        }
        if let Some(leitor) = &self.leitor {
            leitor.fila.0.lock().unwrap_or_else(|e| e.into_inner()).push_back(stem);
            leitor.fila.1.notify_one();
            self.esperando += 1;
        }
        -1
    }

    /// As fatias que trocaram de dono desde a última vez.
    pub fn tomadas(&mut self) -> Vec<i32> {
        std::mem::take(&mut self.tomadas)
    }

    /// Onde a arte desta chave está, ou -1 quando ainda não subiu.
    pub fn slice_of(&self, key: &str) -> i32 { self.fatia_do_arquivo(&covers::Cache::file_name(key)) }

    /// O mesmo, com o nome do arquivo da capa já feito.
    pub fn fatia_do_arquivo(&self, stem: &str) -> i32 { self.resident.get(stem).copied().unwrap_or(-1) }

    /// Procura no cache o que ainda não está no vetor e põe na fila.
    ///
    /// Percorrer o diretório custa uma ida ao disco, então isto NÃO roda todo
    /// quadro: só quando algo indica que o cache mudou.
    /// Put the toast's one icon ahead of background catalogue artwork.
    pub fn prioritize(&mut self, cache: &covers::Cache, key: &str) -> bool {
        let stem = covers::Cache::file_name(key);
        if self.resident.contains_key(&stem) { return false; }
        if let Some(i) = self.queued.iter().position(|(name,_)|name == &stem) {
            self.queued.swap(0,i); return true;
        }
        for ext in ["bc7g","bc7"] {
            let path = cache.root().join(format!("{stem}.{ext}"));
            if path.is_file() { self.queued.insert(0,(stem,path)); return true; }
        }
        false
    }

    pub fn scan(&mut self, cache: &covers::Cache) {
        let na_fila: HashSet<String> = self.queued.iter().map(|(nome, _)| nome.clone()).collect();
        // Sem vaga livre não há o que enfileirar: uma fila que nunca esvazia também
        // impediria a Vitrine de repousar.
        if self.next_slice >= self.capacity {
            self.queued.clear();
            return;
        }
        for path in cache.files() {
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if self.resident.contains_key(stem) || na_fila.contains(stem) {
                continue;
            }
            self.queued.push((stem.to_string(), path));
        }
    }

    /// Onde a próxima capa vai morar: vaga livre, ou a de quem está há mais tempo sem
    /// aparecer. Sem nenhuma das duas, tudo está na tela, e a próxima volta tenta.
    fn vaga_para_capa(&mut self) -> Option<u32> {
        if self.next_slice < self.capacity {
            self.next_slice += 1;
            return Some(self.next_slice - 1);
        }
        let vaga = vaga_mais_antiga(&self.usado, self.ciclo)? as i32;
        self.resident.retain(|_, fatia| *fatia != vaga);
        self.tomadas.push(vaga);
        Some(vaga as u32)
    }

    /// Grava as cópias das próximas fatias na lista de comandos do quadro.
    ///
    /// Devolve quantas subiram, que é zero no caso comum — depois da primeira
    /// sincronização a fila vive vazia e esta função é uma comparação e um
    /// retorno.
    pub unsafe fn flush(&mut self, cmd_list: &ID3D12GraphicsCommandList) -> usize {
        let Some(texture) = self.texture.clone() else {
            return 0;
        };
        if self.esperando == 0 && self.queued.is_empty() {
            return 0;
        }

        let mut uploaded = 0usize;
        let limite = por_quadro(self.item_bytes);
        let mut slices = Vec::with_capacity(limite);
        if self.rodizio {
            self.ciclo += 1;
        }

        // O que o leitor já trouxe: daqui para baixo não há disco.
        if let Some(leitor) = self.leitor.take() {
            while uploaded < limite {
                let Ok((stem, blocks)) = leitor.prontas.try_recv() else { break };
                self.esperando = self.esperando.saturating_sub(1);
                let Some(blocks) = blocks else {
                    self.ausentes.insert(stem);
                    continue;
                };
                if !self.resident.contains_key(&stem) {
                    if let Some(slice) = self.vaga_para_capa() {
                        std::ptr::copy_nonoverlapping(
                            blocks.as_ptr(),
                            self.upload_ptr.add(uploaded * self.item_bytes),
                            self.item_bytes,
                        );
                        if let Some(velha) = self.velhas.remove(&stem) {
                            // A velha volta a ser uma vaga qualquer depois deste ciclo.
                            self.usado[velha as usize] = self.ciclo;
                            self.trocadas.push((velha, slice as i32));
                        }
                        self.resident.insert(stem, slice as i32);
                        self.usado[slice as usize] = self.ciclo;
                        slices.push((uploaded, slice));
                        uploaded += 1;
                    }
                }
                let _ = leitor.sobras.send(blocks);
            }
            self.leitor = Some(leitor);
        }
        /* O que foi pedido direto (a notificação de conquista, a arte de interface): pelo
         * caminho de sempre, lendo aqui. CHEIO, SAI O MAIS ANTIGO: antes o vetor parava
         * de aceitar, e os ícones de todo jogo aberto depois disso nunca chegavam. */
        if !self.queued.is_empty() && uploaded < limite {
            let n = (limite - uploaded).min(self.queued.len());
            let batch: Vec<(String, PathBuf)> = self.queued.drain(..n).collect();
            for (stem, path) in batch {
                if self.resident.contains_key(&stem) {
                    continue;
                }
                let Some(blocks) = covers::read_any(&path, self.item_bytes) else {
                    continue;
                };
                let Some(slice) = self.vaga_para_capa() else { break };
                std::ptr::copy_nonoverlapping(
                    blocks.as_ptr(),
                    self.upload_ptr.add(uploaded * self.item_bytes),
                    self.item_bytes,
                );
                self.resident.insert(stem, slice as i32);
                self.usado[slice as usize] = self.ciclo;
                slices.push((uploaded, slice));
                uploaded += 1;
            }
        }

        if uploaded == 0 {
            return 0;
        }

        cmd_list.ResourceBarrier(&[crate::barrier(
            &texture,
            D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
            D3D12_RESOURCE_STATE_COPY_DEST,
        )]);

        // O passo de linha de textura comprimida é contado em BLOCOS: 512
        // pixels de largura são 128 blocos de 16 bytes.
        let row_pitch = self.width / 4 * crate::bc7::BLOCK_BYTES as u32;

        for (region, slice) in slices {
            let source = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::ManuallyDrop::new(Some(self.upload.clone().into())),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                        Offset: (region * self.item_bytes) as u64,
                        Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                            Format: DXGI_FORMAT_BC7_UNORM,
                            Width: self.width,
                            Height: self.height,
                            Depth: 1,
                            RowPitch: row_pitch,
                        },
                    },
                },
            };
            let destination = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::ManuallyDrop::new(Some(texture.clone().into())),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    SubresourceIndex: slice,
                },
            };
            cmd_list.CopyTextureRegion(&destination, 0, 0, 0, &source, None);
        }

        cmd_list.ResourceBarrier(&[crate::barrier(
            &texture,
            D3D12_RESOURCE_STATE_COPY_DEST,
            D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
        )]);

        uploaded
    }
}

/// Uma capa lida do disco, a caminho da placa.
pub struct LoadedCover {
    pub stem: String,
    pub blocks: Vec<u8>,
}

/// Começa a ler o cache inteiro numa thread própria, ANTES de o dispositivo
/// gráfico existir.
///
/// POR QUE ISTO GANHA DE DIRECTSTORAGE AQUI, E O NÚMERO DIZ: a residência total
/// de mil capas custa 95 ms, dos quais 69 são leitura de disco e 26 são o envio
/// à placa. Enquanto isso, inicializar o driver de vídeo custa 145 ms em que o
/// disco fica parado. Ler durante essa espera esconde os 69 ms por inteiro.
///
/// DirectStorage atacaria os mesmos 69 ms e devolveria talvez vinte deles, ao
/// preço de uma biblioteca redistribuível junto do aplicativo. Aqui a espera
/// que já existe faz o trabalho de graça, e sobra só o envio.
///
/// O CANAL É LIMITADO de propósito. Sem limite, ler cinco mil capas encheria
/// dois gigabytes de memória antes de a placa existir para recebê-las. Com
/// sessenta e quatro em voo são vinte e quatro megabytes, e o leitor pausa
/// sozinho quando o consumidor não acompanha.
pub fn start_reading(
    cache: &covers::Cache,
    resident: &HashMap<String, i32>,
) -> std::sync::mpsc::Receiver<LoadedCover> {
    let pending: Vec<PathBuf> = cache
        .files()
        .into_iter()
        .filter(|path| {
            path.file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|stem| !resident.contains_key(stem))
        })
        .collect();

    let item_bytes = cache.item_bytes();
    let (sender, receiver) = std::sync::mpsc::sync_channel::<LoadedCover>(64);

    std::thread::Builder::new()
        .name("vitrine-capas".into())
        .spawn(move || {
            for path in pending {
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                let Some(blocks) = covers::read_any(&path, item_bytes) else {
                    continue;
                };
                // O envio falha quando o outro lado desistiu; parar aqui evita
                // ler o resto do cache para ninguém.
                if sender
                    .send(LoadedCover {
                        stem: stem.to_string(),
                        blocks,
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .ok();

    receiver
}

impl CoverArray {
    /// Sobe para a placa o que a thread de leitura já trouxe.
    ///
    /// Chamada uma vez, depois de o dispositivo existir. A leitura em si
    /// aconteceu enquanto o driver inicializava.
    pub unsafe fn upload_read(
        &mut self,
        device: &ID3D12Device,
        queue: &ID3D12CommandQueue,
        receiver: std::sync::mpsc::Receiver<LoadedCover>,
    ) -> windows::core::Result<(usize, f64, f64)> {
        let start = crate::input::qpc();

        let Some(texture) = self.texture.clone() else {
            return Ok((0, 0.0, 0.0));
        };

        const CHUNK: usize = 64;
        let staging =
            crate::create_upload_buffer(device, (CHUNK * self.item_bytes) as u64)?;
        let mut mapped = std::ptr::null_mut();
        staging.Map(0, None, Some(&mut mapped))?;
        let staging_ptr = mapped as *mut u8;

        let allocator: ID3D12CommandAllocator =
            device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
        let list: ID3D12GraphicsCommandList =
            device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)?;
        list.Close()?;

        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
        let event = windows::Win32::System::Threading::CreateEventW(None, false, false, None)?;
        let mut fence_value = 0u64;
        let row_pitch = self.width / 4 * crate::bc7::BLOCK_BYTES as u32;

        let mut uploaded = 0usize;
        let mut waited_ticks = 0u64;
        let mut batch: Vec<LoadedCover> = Vec::with_capacity(CHUNK);
        let mut done = false;

        while !done && self.next_slice < self.capacity {
            batch.clear();
            while batch.len() < CHUNK {
                let wait_start = crate::input::qpc();
                match receiver.recv() {
                    Ok(cover) => {
                        waited_ticks += crate::input::qpc() - wait_start;
                        batch.push(cover);
                    }
                    Err(_) => {
                        waited_ticks += crate::input::qpc() - wait_start;
                        done = true;
                        break;
                    }
                }
            }
            if batch.is_empty() {
                break;
            }

            allocator.Reset()?;
            list.Reset(&allocator, None)?;
            list.ResourceBarrier(&[crate::barrier(
                &texture,
                D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
                D3D12_RESOURCE_STATE_COPY_DEST,
            )]);

            for (in_batch, cover) in batch.iter().enumerate() {
                if self.next_slice >= self.capacity {
                    break;
                }
                std::ptr::copy_nonoverlapping(
                    cover.blocks.as_ptr(),
                    staging_ptr.add(in_batch * self.item_bytes),
                    self.item_bytes,
                );

                let slice = self.next_slice;
                self.next_slice += 1;
                self.resident.insert(cover.stem.clone(), slice as i32);

                let source = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: std::mem::ManuallyDrop::new(Some(staging.clone().into())),
                    Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                        PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                            Offset: (in_batch * self.item_bytes) as u64,
                            Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                                Format: DXGI_FORMAT_BC7_UNORM,
                                Width: self.width,
                                Height: self.height,
                                Depth: 1,
                                RowPitch: row_pitch,
                            },
                        },
                    },
                };
                let destination = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: std::mem::ManuallyDrop::new(Some(texture.clone().into())),
                    Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                        SubresourceIndex: slice,
                    },
                };
                list.CopyTextureRegion(&destination, 0, 0, 0, &source, None);
                uploaded += 1;
            }

            list.ResourceBarrier(&[crate::barrier(
                &texture,
                D3D12_RESOURCE_STATE_COPY_DEST,
                D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
            )]);
            list.Close()?;

            use windows::core::Interface;
            queue.ExecuteCommandLists(&[Some(list.cast::<ID3D12CommandList>()?)]);

            fence_value += 1;
            queue.Signal(&fence, fence_value)?;
            if fence.GetCompletedValue() < fence_value {
                fence.SetEventOnCompletion(fence_value, event)?;
                windows::Win32::System::Threading::WaitForSingleObject(
                    event,
                    windows::Win32::System::Threading::INFINITE,
                );
            }
        }

        staging.Unmap(0, None);
        let _ = windows::Win32::Foundation::CloseHandle(event);

        Ok((
            uploaded,
            crate::input::ticks_to_ms(crate::input::qpc() - start),
            crate::input::ticks_to_ms(waited_ticks),
        ))
    }
}

impl CoverArray {
    /// O vetor nasce em comum, e quem o deixa pronto para leitura é a residência total.
    /// Sem ela, é isto, uma vez, antes do primeiro quadro.
    pub unsafe fn pronta_para_ler(
        &mut self,
        device: &ID3D12Device,
        queue: &ID3D12CommandQueue,
    ) -> windows::core::Result<()> {
        let Some(texture) = self.texture.clone() else {
            return Ok(());
        };
        let allocator: ID3D12CommandAllocator =
            device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
        let list: ID3D12GraphicsCommandList =
            device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)?;
        list.ResourceBarrier(&[crate::barrier(
            &texture,
            D3D12_RESOURCE_STATE_COMMON,
            D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
        )]);
        list.Close()?;
        use windows::core::Interface;
        queue.ExecuteCommandLists(&[Some(list.cast::<ID3D12CommandList>()?)]);
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
        let event = windows::Win32::System::Threading::CreateEventW(None, false, false, None)?;
        queue.Signal(&fence, 1)?;
        if fence.GetCompletedValue() < 1 {
            fence.SetEventOnCompletion(1, event)?;
            windows::Win32::System::Threading::WaitForSingleObject(
                event,
                windows::Win32::System::Threading::INFINITE,
            );
        }
        let _ = windows::Win32::Foundation::CloseHandle(event);
        Ok(())
    }

    /// Sobe TODAS as capas do cache antes do primeiro quadro.
    ///
    /// POR QUE ISTO EXISTE: subir quatro por quadro é certo quando a arte chega
    /// aos poucos, e errado quando ela já está toda no disco. Nesse caso o
    /// resultado é a grade preenchendo diante da pessoa — o "pop-in" que não
    /// pode existir. Quem abre o programa com o cache pronto tem que ver a
    /// grade pronta.
    ///
    /// EM LOTES COM ESPERA ENTRE ELES, e não tudo de uma vez: um buffer
    /// intermediário para duas mil capas seriam setecentos e setenta megabytes
    /// reservados de uma vez só. O lote de sessenta e quatro custa vinte e
    /// quatro, e a espera pela placa entre um e outro é o que permite
    /// reaproveitar o mesmo espaço.
    ///
    /// Devolve quantas subiram e quanto tempo levou.
    pub unsafe fn preload_all(
        &mut self,
        device: &ID3D12Device,
        queue: &ID3D12CommandQueue,
        cache: &covers::Cache,
    ) -> windows::core::Result<(usize, f64)> {
        let start = crate::input::qpc();

        self.scan(cache);
        if self.queued.is_empty() {
            return Ok((0, 0.0));
        }

        let chunk = self.queued.len().min(64).max(1);
        let staging = crate::create_upload_buffer(
            device,
            (chunk * self.item_bytes) as u64,
        )?;
        let mut mapped = std::ptr::null_mut();
        staging.Map(0, None, Some(&mut mapped))?;
        let staging_ptr = mapped as *mut u8;

        let allocator: ID3D12CommandAllocator =
            device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
        let list: ID3D12GraphicsCommandList =
            device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)?;
        /* A lista NASCE gravando. Resetar o alocador enquanto ela está aberta é
         * inválido e o driver devolve um erro genérico que não diz nada — foi
         * exatamente o que aconteceu aqui. Fechar antes do laço deixa os dois
         * no estado que o `Reset` de cada volta espera. */
        list.Close()?;
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
        let event = windows::Win32::System::Threading::CreateEventW(None, false, false, None)?;
        let mut fence_value = 0u64;

        let texture = match self.texture.clone() {
            Some(texture) => texture,
            None => return Ok((0, 0.0)),
        };
        let row_pitch = self.width / 4 * crate::bc7::BLOCK_BYTES as u32;
        let mut uploaded = 0usize;
        /* Separar leitura de disco do envio à placa é o que decide se vale
         * trocar este caminho por DirectStorage. Se o disco não é o gargalo,
         * não vale — e a resposta tem que vir do número, não da reputação da
         * tecnologia. */
        let mut read_ticks = 0u64;
        /* O PRIMEIRO LOTE, e não "nenhuma subiu ainda": um lote inteiro de capas que não
         * deu para ler também passa o recurso para "pronto para leitura", e o seguinte
         * mentiria o estado de partida da barreira. */
        let mut primeiro_lote = true;

        while !self.queued.is_empty() && self.next_slice < self.capacity {
            let batch: Vec<(String, PathBuf)> = self
                .queued
                .drain(..self.queued.len().min(chunk))
                .collect();

            allocator.Reset()?;
            list.Reset(&allocator, None)?;
            list.ResourceBarrier(&[crate::barrier(
                &texture,
                if primeiro_lote {
                    // O recurso nasce em comum; so depois do primeiro lote ele
                    // esta em "pronto para leitura".
                    D3D12_RESOURCE_STATE_COMMON
                } else {
                    D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE
                },
                D3D12_RESOURCE_STATE_COPY_DEST,
            )]);
            primeiro_lote = false;

            let mut in_batch = 0usize;
            for (stem, path) in batch {
                if self.next_slice >= self.capacity {
                    break;
                }
                let read_start = crate::input::qpc();
                let Some(blocks) = covers::read_any(&path, self.item_bytes) else {
                    continue;
                };
                read_ticks += crate::input::qpc() - read_start;

                std::ptr::copy_nonoverlapping(
                    blocks.as_ptr(),
                    staging_ptr.add(in_batch * self.item_bytes),
                    self.item_bytes,
                );

                let slice = self.next_slice;
                self.next_slice += 1;
                self.resident.insert(stem, slice as i32);

                let source = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: std::mem::ManuallyDrop::new(Some(staging.clone().into())),
                    Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                        PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                            Offset: (in_batch * self.item_bytes) as u64,
                            Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                                Format: DXGI_FORMAT_BC7_UNORM,
                                Width: self.width,
                                Height: self.height,
                                Depth: 1,
                                RowPitch: row_pitch,
                            },
                        },
                    },
                };
                let destination = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: std::mem::ManuallyDrop::new(Some(texture.clone().into())),
                    Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                        SubresourceIndex: slice,
                    },
                };
                list.CopyTextureRegion(&destination, 0, 0, 0, &source, None);

                in_batch += 1;
                uploaded += 1;
            }

            list.ResourceBarrier(&[crate::barrier(
                &texture,
                D3D12_RESOURCE_STATE_COPY_DEST,
                D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
            )]);
            list.Close()?;

            use windows::core::Interface;
            queue.ExecuteCommandLists(&[Some(list.cast::<ID3D12CommandList>()?)]);

            // Esperar antes de reusar o espaço: escrever por cima do que a
            // placa ainda está lendo daria capa embaralhada, e o defeito só
            // apareceria sob carga.
            fence_value += 1;
            queue.Signal(&fence, fence_value)?;
            if fence.GetCompletedValue() < fence_value {
                fence.SetEventOnCompletion(fence_value, event)?;
                windows::Win32::System::Threading::WaitForSingleObject(
                    event,
                    windows::Win32::System::Threading::INFINITE,
                );
            }
        }

        staging.Unmap(0, None);
        let _ = windows::Win32::Foundation::CloseHandle(event);

        let total_ms = crate::input::ticks_to_ms(crate::input::qpc() - start);
        let read_ms = crate::input::ticks_to_ms(read_ticks);
        println!(
            "  leitura do disco          {read_ms:.0} ms de {total_ms:.0} ms"
        );
        Ok((uploaded, total_ms))
    }

    /// A mesma residência total, mas lendo por DirectStorage.
    ///
    /// A DIFERENÇA DE VERDADE está no que NÃO acontece: nenhum buffer
    /// intermediário nosso, nenhuma cópia pela CPU, nenhuma lista de comandos
    /// gravando cópias. O pedido vai para a controladora do disco e o dado
    /// chega na memória de vídeo por acesso direto.
    ///
    /// TODOS os pedidos entram na fila antes de qualquer submissão, mesmo
    /// quando são mais do que a fila comporta. Submeter um por um
    /// desperdiçaria a razão de existir da fila, que é o hardware escolher a
    /// ordem que rende mais no disco.
    ///
    /// POR QUE ISSO É SEGURO COM MAIS CAPAS QUE VAGAS, que é a pergunta óbvia:
    /// o `dstorage.h` diz que o pedido fica na fila "até `Submit` ser chamado
    /// OU até a fila estar meio cheia". A metade é o gatilho automático. A fila
    /// se esvazia sozinha durante o enfileiramento, e o bloqueio que a
    /// documentação menciona é contrapressão — espera por uma vaga que está
    /// vindo — e não impasse.
    ///
    /// MEDIDO, porque eu tinha suposto o contrário e a suposição estava errada:
    /// mil e nove capas por uma fila de 128 vagas passam sem travar, e passam
    /// mais rápido assim (73 ms) do que forçando uma submissão a cada lote
    /// cheio (101 ms). Forçar corta justamente o agrupamento que o gatilho da
    /// metade faria melhor sozinho. Reproduzir com `--dstorage-capacity 128`.
    pub unsafe fn preload_direct(
        &mut self,
        device: &ID3D12Device,
        queue: &ID3D12CommandQueue,
        cache: &covers::Cache,
        storage: &crate::dstorage::DirectStorage,
    ) -> windows::core::Result<(usize, f64)> {
        let start = crate::input::qpc();

        self.scan(cache);
        let Some(texture) = self.texture.clone() else {
            return Ok((0, 0.0));
        };
        if self.queued.is_empty() {
            return Ok((0, 0.0));
        }

        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
        let event = windows::Win32::System::Threading::CreateEventW(None, false, false, None)?;

        /* Os arquivos abertos precisam VIVER até a fila terminar. Fechar um
         * antes disso deixaria o pedido apontando para nada, e o defeito
         * apareceria como capa faltando de vez em quando — o pior tipo. */
        let mut open_files = Vec::with_capacity(self.queued.len());
        /* O LOTE INTEIRO É MONTADO ANTES DE QUALQUER CHAMADA. A partir do
         * DirectStorage 1.3 ele vai numa travessia de COM só, junto com a
         * cerca; antes disso vira um laço aqui dentro e o resultado é o mesmo. */
        let mut batch = Vec::with_capacity(self.queued.len());
        let mut uploaded = 0usize;

        let pending: Vec<(String, PathBuf)> = self.queued.drain(..).collect();
        for (stem, path) in pending {
            if self.next_slice >= self.capacity {
                break;
            }
            /* O TAMANHO NO DISCO separa a capa comprimida da crua: iguais, o
             * pedido vai sem compressão; diferentes, a placa descomprime.
             *
             * A EXTENSÃO RESPONDE SEM IR AO DISCO, e essa é a diferença entre
             * 63 e 109 ms. Perguntar o tamanho de mil arquivos custa mil idas
             * ao sistema de arquivos, e cada uma abre e fecha o arquivo — 46 ms
             * só nisso, mais do que a leitura dos 387 MB inteiros. A capa crua
             * tem tamanho conhecido em tempo de compilação e não precisa ser
             * perguntada; só a comprimida precisa. */
            let on_disk = if path.extension().is_some_and(|e| e == "bc7g") {
                match std::fs::metadata(&path) {
                    Ok(meta) if meta.len() > 0 => meta.len() as u32,
                    _ => continue,
                }
            } else {
                self.item_bytes as u32
            };
            let Some(file) = storage.open(&path) else {
                continue;
            };

            let slice = self.next_slice;
            self.next_slice += 1;
            self.resident.insert(stem, slice as i32);

            batch.push(storage.texture_batch_entry(
                &file,
                on_disk,
                self.item_bytes as u32,
                &texture,
                slice,
                self.width,
                self.height,
            ));
            open_files.push(file);
            uploaded += 1;
        }

        if uploaded == 0 {
            return Ok((0, 0.0));
        }

        storage.submit_batch(&batch, &fence, 1);
        if fence.GetCompletedValue() < 1 {
            fence.SetEventOnCompletion(1, event)?;
            windows::Win32::System::Threading::WaitForSingleObject(
                event,
                windows::Win32::System::Threading::INFINITE,
            );
        }

        /* O DirectStorage nao reclama sozinho: pedido recusado vira fatia
         * preta e silencio. Perguntar custa uma chamada por carga. */
        if let Some((count, hr, file)) = storage.first_error() {
            eprintln!("directstorage: {count} pedidos falharam, primeiro {hr:?} em {file}");
        }

        // O recurso sai de comum para pronto para leitura, que é onde o envio
        // por quadro espera encontrá-lo daqui em diante.
        let allocator: ID3D12CommandAllocator =
            device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
        let list: ID3D12GraphicsCommandList =
            device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)?;
        list.ResourceBarrier(&[crate::barrier(
            &texture,
            D3D12_RESOURCE_STATE_COMMON,
            D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
        )]);
        list.Close()?;

        use windows::core::Interface;
        queue.ExecuteCommandLists(&[Some(list.cast::<ID3D12CommandList>()?)]);
        queue.Signal(&fence, 2)?;
        if fence.GetCompletedValue() < 2 {
            fence.SetEventOnCompletion(2, event)?;
            windows::Win32::System::Threading::WaitForSingleObject(
                event,
                windows::Win32::System::Threading::INFINITE,
            );
        }

        let _ = windows::Win32::Foundation::CloseHandle(event);
        drop(open_files);

        Ok((
            uploaded,
            crate::input::ticks_to_ms(crate::input::qpc() - start),
        ))
    }

    /// Aumenta o vetor quando a biblioteca é maior que ele.
    ///
    /// As fatias já residentes são esquecidas e reenfileiradas em vez de
    /// copiadas de vetor para vetor. Copiar seria mais rápido, mas exigiria uma
    /// sincronização com a placa no meio do laço; reenfileirar aproveita o
    /// caminho de envio que já existe e o custo se dilui em quatro fatias por
    /// quadro. Isto acontece UMA vez, durante a primeira sincronização.
    pub unsafe fn grow_to(
        &mut self,
        device: &ID3D12Device,
        wanted: u32,
    ) -> windows::core::Result<bool> {
        let wanted = capped(wanted).min(self.limite);
        if wanted <= self.capacity {
            return Ok(false);
        }
        self.create_texture(device, wanted)?;
        self.resident.clear();
        self.next_slice = 0;
        self.queued.clear();
        self.tomadas.clear();
        Ok(true)
    }
}

// O ponteiro mapeado pertence a este objeto e ninguém mais o toca; o recurso do
// DirectX já é seguro de mover entre threads.
unsafe impl Send for CoverArray {}

#[cfg(test)]
mod limit_tests {
    /// O leitor acha a capa, reaproveita o buffer e diz quando ela não existe.
    #[test]
    fn o_leitor_traz_a_capa_e_avisa_a_que_nao_existe() {
        let raiz = std::env::temp_dir().join(format!("vitrine-leitor-{}", std::process::id()));
        std::fs::create_dir_all(&raiz).unwrap();
        std::fs::write(raiz.join("boa.bc7"), [7u8; 16]).unwrap();
        std::fs::write(raiz.join("torta.bc7"), [7u8; 5]).unwrap();
        let leitor = super::Leitor::ligar(raiz.clone(), 16).unwrap();
        for nome in ["boa", "torta", "sumida"] {
            leitor.fila.0.lock().unwrap().push_back(nome.to_string());
            leitor.fila.1.notify_one();
        }
        let espera = std::time::Duration::from_secs(5);
        let (nome, blocos) = leitor.prontas.recv_timeout(espera).unwrap();
        assert_eq!((nome.as_str(), blocos), ("boa", Some(vec![7u8; 16])));
        assert_eq!(leitor.prontas.recv_timeout(espera).unwrap(), ("torta".to_string(), None));
        assert_eq!(leitor.prontas.recv_timeout(espera).unwrap(), ("sumida".to_string(), None));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Um catálogo de dezenas de milhares de títulos não pode pedir ao
    /// Direct3D um vetor maior que o teto dele.
    #[test]
    fn cover_array_never_exceeds_the_d3d12_array_limit() {
        assert_eq!(super::capped(43_000), super::MAX_SLICES);
        assert_eq!(super::capped(1_009), 1_009);
        assert!(super::MAX_SLICES <= u16::MAX as u32);
        assert!(super::VAGAS_DE_CAPAS <= super::MAX_SLICES);
    }

    /// Sai quem está há mais tempo sem aparecer, e nunca quem está na tela.
    #[test]
    fn a_vaga_vem_de_quem_esta_longe_da_tela() {
        assert_eq!(super::vaga_mais_antiga(&[5, 2, 9], 10), Some(1));
        assert_eq!(super::vaga_mais_antiga(&[10, 2, 10], 10), Some(1));
        assert_eq!(super::vaga_mais_antiga(&[10, 10], 10), None, "tudo na tela: ninguém sai");
        assert_eq!(super::vaga_mais_antiga(&[], 10), None);
    }
}
