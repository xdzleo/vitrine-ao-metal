//! Põe o redistribuível do DirectStorage ao lado do executável.
//!
//! POR QUE UM SCRIPT E NÃO UMA INSTRUÇÃO NO LEIA-ME: `dstorage.dll` não faz
//! parte do Windows, e o programa o carrega pelo nome em tempo de execução.
//! Sem ele ao lado do executável, `LoadLibrary` procura no PATH, não acha, e o
//! DirectStorage some sem barulho — o programa continua funcionando pelo
//! caminho comum e ninguém percebe que perdeu quatro vezes na leitura. Copiar
//! na build é a única forma de isso não depender de alguém lembrar.
//!
//! A ausência não é erro de build: quem clonar sem os binários compila e roda,
//! e o relatório diz por qual caminho a leitura foi.
fn main() {
    println!("cargo:rerun-if-changed=runtime_src");

    let Ok(out) = std::env::var("OUT_DIR") else {
        return;
    };
    // OUT_DIR é .../target/<perfil>/build/<pacote>-<hash>/out; o executável
    // fica três níveis acima.
    let mut destination = std::path::PathBuf::from(&out);
    for _ in 0..3 {
        destination.pop();
    }

    for name in ["dstorage.dll", "dstoragecore.dll"] {
        let source = std::path::Path::new("runtime_src").join(name);
        if source.exists() {
            let _ = std::fs::copy(&source, destination.join(name));
        }
    }
}
