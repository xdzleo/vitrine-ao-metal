//! O que a ficha mostra do jogo NO DISCO: a API gráfica que ele usa e o tamanho da pasta.
//!
//! As duas coisas custam leitura de disco (o executável inteiro, a pasta inteira), então
//! saem numa thread própria e chegam à ficha em dois tempos: a API primeiro, que é rápida,
//! e o tamanho depois.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// A resposta para a ficha. `alvo` é a chave: a ficha pode ter trocado no caminho.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Local {
    pub alvo: String,
    /// "DX12", "DX11", "Vulkan"… vazio quando não deu para saber.
    pub api: &'static str,
    /// O tamanho da pasta do jogo; `None` enquanto ainda soma.
    pub bytes: Option<u64>,
}

pub struct Servico {
    tx: mpsc::Sender<crate::renodx::Jogo>,
    rx: mpsc::Receiver<Local>,
}

impl Servico {
    pub fn start() -> Self {
        let (tx, pedidos) = mpsc::channel::<crate::renodx::Jogo>();
        let (respostas, rx) = mpsc::channel::<Local>();
        let _ = std::thread::Builder::new().name("vitrine-ficha-local".into()).spawn(move || {
            while let Ok(mut jogo) = pedidos.recv() {
                // Só a última ficha pedida interessa.
                while let Ok(depois) = pedidos.try_recv() {
                    jogo = depois;
                }
                let Some(pasta) = jogo.pasta.clone().filter(|p| p.is_dir()) else { continue };
                let exe = jogo.exe.clone().filter(|e| e.is_file())
                    .or_else(|| crate::renodx::executavel_do_jogo(&pasta, &jogo.nome, None));
                let api = exe.as_deref().map(api_grafica).unwrap_or("");
                let mut local = Local { alvo: jogo.alvo.clone(), api, bytes: None };
                let _ = respostas.send(local.clone());
                crate::wake::notify();
                local.bytes = Some(tamanho_da_pasta(&pasta));
                let _ = respostas.send(local);
                crate::wake::notify();
            }
        });
        Self { tx, rx }
    }

    pub fn send(&self, jogo: crate::renodx::Jogo) {
        let _ = self.tx.send(jogo);
    }

    pub fn poll(&self) -> Option<Local> {
        self.rx.try_recv().ok()
    }
}

/// A soma dos arquivos da pasta, descendo nas de dentro. Atalhos de pasta (junções)
/// não são seguidos: contariam outro disco, ou dariam a volta.
pub fn tamanho_da_pasta(pasta: &Path) -> u64 {
    let mut total = 0u64;
    let mut fila: Vec<PathBuf> = vec![pasta.to_path_buf()];
    while let Some(dir) = fila.pop() {
        let Ok(entradas) = std::fs::read_dir(&dir) else { continue };
        for entrada in entradas.flatten() {
            let Ok(tipo) = entrada.file_type() else { continue };
            if tipo.is_symlink() {
                continue;
            }
            if tipo.is_dir() {
                fila.push(entrada.path());
            } else if let Ok(m) = entrada.metadata() {
                total += m.len();
            }
        }
    }
    total
}

/// A API gráfica do jogo, pelo executável que renderiza.
///
/// É O QUE O BINÁRIO DIZ, E NÃO UMA MEDIÇÃO: o jogo não está aberto. A tabela de
/// importação responde na maioria; o resto carrega a API por `LoadLibrary` e só a
/// menciona por nome, então o arquivo é varrido atrás dela. Um jogo que traz as duas
/// (Direct3D 11 e 12) sai como "DX11/DX12": qual das duas roda é opção dele.
pub fn api_grafica(exe: &Path) -> &'static str {
    let dir = exe.parent().unwrap_or(Path::new("."));
    /* UNITY: o executável é um lançador de poucos kilobytes, e quem desenha é a
     * `UnityPlayer.dll`. Ela menciona todas as APIs que o motor conhece, então a
     * menção não vale nada aqui: fica o que ela importa (Direct3D 11, o padrão). */
    let unity = dir.join("UnityPlayer.dll");
    // A Unity antiga nao tem a DLL: o motor esta no proprio executavel, e a pasta
    // `<jogo>_Data` ao lado e a assinatura dela.
    let unity_antiga = exe.file_stem().is_some_and(|n| dir.join(format!("{}_Data", n.to_string_lossy())).is_dir());
    if unity.is_file() || unity_antiga {
        // O motor importa o OpenGL e abre o Direct3D por nome (o Cuphead saia "OpenGL").
        // O padrao dele no Windows e o Direct3D 11; o 12 so conta se vier importado.
        let motor = if unity.is_file() { unity.as_path() } else { exe };
        let dx12 = crate::renodx::ler_pe(motor).is_some_and(|p| p.imports.iter().any(|i| i == "d3d12.dll"));
        return if dx12 { "DX12" } else { "DX11" };
    }
    let (alvo, varrer) = (exe, true);
    let importa = crate::renodx::ler_pe(alvo).map(|p| p.imports).unwrap_or_default();
    // O Agility SDK (Direct3D 12 atualizado) vem ao lado do executável.
    let agility = dir.join("D3D12Core.dll").is_file() || dir.join("D3D12").join("D3D12Core.dll").is_file();
    let bytes = if varrer && std::fs::metadata(alvo).is_ok_and(|m| m.len() <= 768 << 20) { std::fs::read(alvo).unwrap_or_default() } else { Vec::new() };
    classificar(&importa, agility, &bytes)
}

/// Puro, para testar: as importações, o Agility SDK na pasta e os bytes do binário.
fn classificar(importa: &[String], agility: bool, bytes: &[u8]) -> &'static str {
    let tem = |n: &str| importa.iter().any(|i| i == n);
    let menciona = |n: &str| {
        let largo: Vec<u8> = n.bytes().flat_map(|c| [c, 0]).collect();
        contem(bytes, n.as_bytes()) || contem(bytes, &largo)
    };
    let dx12_declarado = tem("d3d12.dll") || agility;
    let dx12 = dx12_declarado || menciona("d3d12.dll");
    let dx11 = tem("d3d11.dll") || menciona("d3d11.dll");
    if dx12 && dx11 && !dx12_declarado {
        "DX11/DX12"
    } else if dx12 {
        "DX12"
    } else if dx11 {
        "DX11"
    } else if tem("vulkan-1.dll") || menciona("vulkan-1.dll") {
        "Vulkan"
    } else if tem("d3d10.dll") || tem("d3d10_1.dll") || menciona("d3d10.dll") {
        "DX10"
    } else if tem("d3d9.dll") {
        "DX9"
    } else if tem("d3d8.dll") {
        "DX8"
    } else if tem("opengl32.dll") {
        "OpenGL"
    } else if tem("ddraw.dll") {
        "DirectDraw"
    } else {
        ""
    }
}

fn contem(b: &[u8], agulha: &[u8]) -> bool {
    // A primeira letra, nas duas caixas, corta a busca: a varredura cobre centenas de MB.
    let (a, z) = (agulha[0].to_ascii_lowercase(), agulha[0].to_ascii_uppercase());
    agulha.len() <= b.len()
        && b.windows(agulha.len()).any(|w| (w[0] == a || w[0] == z) && w.eq_ignore_ascii_case(agulha))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn i(nomes: &[&str]) -> Vec<String> {
        nomes.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn a_api_sai_do_que_o_binario_importa_ou_menciona() {
        assert_eq!(classificar(&i(&["kernel32.dll", "d3d12.dll", "dxgi.dll"]), false, b""), "DX12");
        // Unreal de shipping importa as duas RHI: a mais nova é a que conta.
        assert_eq!(classificar(&i(&["d3d11.dll", "d3d12.dll"]), false, b""), "DX12");
        assert_eq!(classificar(&i(&["d3d11.dll"]), false, b""), "DX11");
        // Importa a 11 e carrega a 12 por nome: o jogo escolhe.
        assert_eq!(classificar(&i(&["d3d11.dll"]), false, b"xx D3D12.DLL xx"), "DX11/DX12");
        // O Agility SDK ao lado do executável decide pela 12.
        assert_eq!(classificar(&i(&["d3d11.dll"]), true, b""), "DX12");
        // Só a menção, em UTF-16.
        let largo: Vec<u8> = "d3d11.dll".bytes().flat_map(|c| [c, 0]).collect();
        assert_eq!(classificar(&i(&["kernel32.dll"]), false, &largo), "DX11");
        assert_eq!(classificar(&i(&["vulkan-1.dll"]), false, b""), "Vulkan");
        assert_eq!(classificar(&i(&["d3d9.dll"]), false, b""), "DX9");
        assert_eq!(classificar(&i(&["opengl32.dll"]), false, b""), "OpenGL");
        assert_eq!(classificar(&i(&["kernel32.dll"]), false, b"nada"), "");
    }

    #[test]
    fn a_pasta_soma_os_arquivos_de_dentro() {
        let raiz = std::env::temp_dir().join(format!("vitrine-ficha-local-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(raiz.join("a").join("b")).unwrap();
        std::fs::write(raiz.join("x.bin"), [0u8; 100]).unwrap();
        std::fs::write(raiz.join("a").join("b").join("y.bin"), [0u8; 23]).unwrap();
        assert_eq!(tamanho_da_pasta(&raiz), 123);
        assert_eq!(tamanho_da_pasta(&raiz.join("nao-existe")), 0);
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
