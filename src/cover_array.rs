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

#![allow(dead_code)]

use std::collections::HashMap;
use std::path::PathBuf;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use crate::covers;

/// Fatias enviadas por quadro. Ver a nota no topo do arquivo.
const UPLOADS_PER_FRAME: usize = 4;
/// Capacidade mínima. Reservar para menos que isto obrigaria a crescer logo na
/// primeira sincronização de qualquer conta com jogos.
const MIN_CAPACITY: u32 = 256;

pub struct CoverArray {
    texture: Option<ID3D12Resource>,
    upload: ID3D12Resource,
    upload_ptr: *mut u8,
    capacity: u32,
    /// Nome do arquivo de cache até a fatia onde ele foi parar.
    resident: HashMap<String, i32>,
    next_slice: u32,
    /// Capas prontas no disco esperando lugar no vetor.
    queued: Vec<(String, PathBuf)>,
    descriptor: D3D12_CPU_DESCRIPTOR_HANDLE,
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
        let capacity = wanted.max(MIN_CAPACITY);

        let upload = crate::create_upload_buffer(
            device,
            (UPLOADS_PER_FRAME * covers::COVER_BYTES) as u64,
        )?;
        let mut mapped = std::ptr::null_mut();
        upload.Map(0, None, Some(&mut mapped))?;

        let mut array = Self {
            texture: None,
            upload,
            upload_ptr: mapped as *mut u8,
            capacity,
            resident: HashMap::new(),
            next_slice: 0,
            queued: Vec::new(),
            descriptor,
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
                Width: covers::COVER_WIDTH as u64,
                Height: covers::COVER_HEIGHT,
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
            // Nasce pronto para leitura: as cópias transitam para destino e
            // voltam, quadro a quadro, em vez de o recurso inteiro trocar de
            // estado a cada envio.
            D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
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
        Ok(())
    }

    pub fn capacity(&self) -> u32 {
        self.capacity
    }

    pub fn resident_count(&self) -> usize {
        self.resident.len()
    }

    pub fn pending(&self) -> usize {
        self.queued.len()
    }

    /// Onde a arte desta chave está, ou -1 quando ainda não subiu.
    pub fn slice_of(&self, key: &str) -> i32 {
        self.resident
            .get(&covers::Cache::file_name(key))
            .copied()
            .unwrap_or(-1)
    }

    /// Procura no cache o que ainda não está no vetor e põe na fila.
    ///
    /// Percorrer o diretório custa uma ida ao disco, então isto NÃO roda todo
    /// quadro: só quando algo indica que o cache mudou.
    pub fn scan(&mut self, cache: &covers::Cache) {
        for path in cache.files() {
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if self.resident.contains_key(stem) {
                continue;
            }
            if self.queued.iter().any(|(name, _)| name == stem) {
                continue;
            }
            self.queued.push((stem.to_string(), path));
        }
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
        if self.queued.is_empty() || self.next_slice >= self.capacity {
            return 0;
        }

        let batch: Vec<(String, PathBuf)> = self
            .queued
            .drain(..self.queued.len().min(UPLOADS_PER_FRAME))
            .collect();

        let mut uploaded = 0usize;
        let mut slices = Vec::with_capacity(batch.len());

        for (stem, path) in batch {
            if self.next_slice >= self.capacity {
                break;
            }
            let Ok(blocks) = std::fs::read(&path) else {
                continue;
            };
            if blocks.len() != covers::COVER_BYTES {
                continue;
            }

            std::ptr::copy_nonoverlapping(
                blocks.as_ptr(),
                self.upload_ptr.add(uploaded * covers::COVER_BYTES),
                covers::COVER_BYTES,
            );

            let slice = self.next_slice;
            self.next_slice += 1;
            self.resident.insert(stem, slice as i32);
            slices.push((uploaded, slice));
            uploaded += 1;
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
        let row_pitch = covers::COVER_WIDTH / 4 * crate::bc7::BLOCK_BYTES as u32;

        for (region, slice) in slices {
            let source = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::ManuallyDrop::new(Some(self.upload.clone().into())),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                        Offset: (region * covers::COVER_BYTES) as u64,
                        Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                            Format: DXGI_FORMAT_BC7_UNORM,
                            Width: covers::COVER_WIDTH,
                            Height: covers::COVER_HEIGHT,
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
        if wanted <= self.capacity {
            return Ok(false);
        }
        self.create_texture(device, wanted)?;
        self.resident.clear();
        self.next_slice = 0;
        self.queued.clear();
        Ok(true)
    }
}

// O ponteiro mapeado pertence a este objeto e ninguém mais o toca; o recurso do
// DirectX já é seguro de mover entre threads.
unsafe impl Send for CoverArray {}
