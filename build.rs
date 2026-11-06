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
    println!("cargo:rerun-if-changed=src/capture_audio.cpp");
    cc::Build::new().cpp(true).file("src/capture_audio.cpp").flag_if_supported("/std:c++17").flag_if_supported("/EHsc").compile("vitrine_capture_audio");
    println!("cargo:rustc-link-lib=Mmdevapi");
    println!("cargo:rerun-if-changed=src/gameinput_native.cpp");
    println!("cargo:rerun-if-changed=vendor/gameinput");
    cc::Build::new().cpp(true).file("src/gameinput_native.cpp").include("vendor/gameinput")
        .flag_if_supported("/std:c++17").flag_if_supported("/EHsc").compile("vitrine_gameinput");
    println!("cargo:rustc-link-search=native={}/vendor/gameinput",std::env::var("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rustc-link-lib=static=GameInput");
    println!("cargo:rustc-link-lib=advapi32");
    println!("cargo:rustc-link-lib=ole32");
    println!("cargo:rerun-if-changed=assets/console/app.rc");
    println!("cargo:rerun-if-changed=assets/console/app.ico");
    embed_resource::compile_for("assets/console/app.rc", &["vitrine"], embed_resource::NONE)
        .manifest_required().expect("compilar ícone do executável");
    println!("cargo:rerun-if-changed=assets/console/recovery.rc");
    println!("cargo:rerun-if-changed=assets/console/recovery");
    embed_resource::compile_for("assets/console/recovery.rc", &["vitrine_shell"], embed_resource::NONE)
        .manifest_required().expect("compilar recursos da recuperação");
    println!("cargo:rerun-if-changed=runtime_src");
    println!("cargo:rerun-if-changed=assets/console");

    let Ok(out) = std::env::var("OUT_DIR") else {
        return;
    };
    // OUT_DIR é .../target/<perfil>/build/<pacote>-<hash>/out; o executável
    // fica três níveis acima.
    let mut destination = std::path::PathBuf::from(&out);
    for _ in 0..3 {
        destination.pop();
    }

    println!("cargo:rerun-if-changed=runtime/media");
    for name in ["ffmpeg.exe","ffprobe.exe","avformat-63.dll","avcodec-63.dll","avdevice-63.dll","avfilter-12.dll","avutil-61.dll","swscale-10.dll","swresample-7.dll","LICENSE.txt"] {
        let source=std::path::Path::new("runtime/media").join(name);
        if source.exists(){let target=destination.join("media");std::fs::create_dir_all(&target).expect("media directory");std::fs::copy(source,target.join(name)).expect("media runtime");}
    }
    for name in ["dstorage.dll", "dstoragecore.dll"] {
        let source = std::path::Path::new("runtime_src").join(name);
        if source.exists() {
            let _ = std::fs::copy(&source, destination.join(name));
        }
    }
    println!("cargo:rerun-if-changed=vendor/aria2");
    std::fs::create_dir_all(destination.join("media")).expect("criar pasta dos componentes");
    std::fs::copy("vendor/aria2/aria2c.exe",destination.join("media/aria2c.exe")).expect("copiar motor torrent verificado");
    println!("cargo:rerun-if-changed=vendor/hatchzip");
    std::fs::copy("vendor/hatchzip/hatchzip.exe",destination.join("media/hatchzip.exe")).expect("copiar extrator verificado");
    println!("cargo:rerun-if-changed=vendor/hydra-torrent");
    std::fs::copy("vendor/hydra-torrent/hydra_torrent_bridge.dll",destination.join("media/hydra_torrent_bridge.dll")).expect("copiar motor de magnets verificado");
    println!("cargo:rerun-if-changed=vendor/innoextract");
    std::fs::copy("vendor/innoextract/innoextract.exe",destination.join("media/innoextract.exe")).expect("copiar innoextract verificado");
    println!("cargo:rerun-if-changed=vendor/unarc-host");
    std::fs::copy("vendor/unarc-host/unarc_host.exe",destination.join("media/unarc_host.exe")).expect("copiar desempacotador da DODI verificado");
    println!("cargo:rerun-if-changed=vendor/xodus");
    std::fs::copy("vendor/xodus/xodus-cli.exe",destination.join("media/xodus-cli.exe")).expect("copiar o backend do Xodus Nexus verificado");
    std::fs::copy("vendor/xodus/xodus-service.exe",destination.join("media/xodus-service.exe")).expect("copiar o serviço do Xodus Nexus verificado");
    // O xgameruntime.dll aberto do Nexus: vai ao lado do executável de cada jogo da conta.
    std::fs::create_dir_all(destination.join("media/xbox-runtime")).expect("criar media/xbox-runtime");
    for dll in ["xgameruntime.dll", "gamingtcui.dll"] {
        std::fs::copy(std::path::Path::new("vendor/xodus").join(dll),destination.join("media/xbox-runtime").join(dll)).expect("copiar o runtime do Nexus verificado");
    }
    for name in ["ambient", "symbols", "brand", "controllers"] {
        let source = std::path::Path::new("assets/console").join(name);
        let target = destination.join("assets/console").join(name);
        if let Ok(entries) = std::fs::read_dir(source) {
            std::fs::create_dir_all(&target).expect("criar pasta da arte");
            for entry in entries.flatten() {
                if entry.path().extension().is_some_and(|v| v == "bc7") {
                    std::fs::copy(entry.path(), target.join(entry.file_name())).expect("copiar arte BC7");
                }
            }
        }
    }
    let notices = destination.join("assets/console");
    std::fs::create_dir_all(&notices).expect("criar pasta de avisos da arte");
    for name in ["CONTROLLER-NOTICES.md", "controller-provenance.json"] {
        std::fs::copy(std::path::Path::new("assets/console").join(name),notices.join(name))
            .expect("copiar origem e licença dos ícones");
    }
}
