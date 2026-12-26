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
    println!("cargo:rerun-if-changed=src/remote_play/view.cpp");
    cc::Build::new().cpp(true).file("src/remote_play/view.cpp")
        .flag_if_supported("/std:c++17").flag_if_supported("/EHsc").flag_if_supported("/utf-8")
        .compile("vitrine_remote_view");
    println!("cargo:rustc-link-lib=d3d11");
    println!("cargo:rustc-link-lib=dxgi");
    println!("cargo:rustc-link-lib=d3dcompiler");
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
    background_components(&destination, std::path::Path::new(&out));

    trophynx(&destination, std::path::Path::new(&out));
    barra(&destination, std::path::Path::new(&out));
    dlss5(&destination, std::path::Path::new(&out));
    retomar(&destination, std::path::Path::new(&out));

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
    std::fs::create_dir_all(destination.join("media")).expect("criar pasta dos componentes");
    println!("cargo:rerun-if-changed=vendor/hatchzip");
    std::fs::copy("vendor/hatchzip/hatchzip.exe",destination.join("media/hatchzip.exe")).expect("copiar extrator verificado");
    println!("cargo:rerun-if-changed=vendor/hydra-torrent");
    std::fs::copy("vendor/hydra-torrent/hydra_torrent_bridge.dll",destination.join("media/hydra_torrent_bridge.dll")).expect("copiar motor de torrent verificado");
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
    for name in ["ambient", "symbols", "brand", "controllers", "boot"] {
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
    // Os pictogramas da interface são do Phosphor (MIT): a licença vai junto.
    println!("cargo:rerun-if-changed=assets/console/icones");
    std::fs::copy("assets/console/icones/PHOSPHOR-LICENSE.txt", notices.join("PHOSPHOR-LICENSE.txt"))
        .expect("copiar a licença dos pictogramas");
}

/// A guarda da barra de tarefas, a DLL que vai dentro do Explorer: ver `native/barra/barra.cpp`.
fn barra(destination: &std::path::Path, out: &std::path::Path) {
    println!("cargo:rerun-if-changed=native/barra");
    let fonte = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("native/barra/barra.cpp");
    let work = out.join("barra");
    std::fs::create_dir_all(&work).expect("pasta da barra");
    let dll = work.join("tungsten_barra.dll");
    /* O MESMO CÓDIGO, O MESMO ARQUIVO, em qualquer perfil e em qualquer dia. O Explorer guarda cada
     * cópia diferente até reiniciar, e a data que o vinculador grava bastava para ela ser diferente:
     * um Explorer de 31 horas foi achado com 92 (de compilações de teste). `/Brepro` tira a data. */
    let mut cmd = cc::Build::new().target("x86_64-pc-windows-msvc").opt_level(2).debug(false).get_compiler().to_command();
    cmd.current_dir(&work).args(["/nologo", "/O2", "/MT", "/LD", "/std:c++17", "/utf-8", "/W4", "/WX", "/Brepro"]).arg(&fonte)
        .arg(format!("/Fe:{}", dll.display())).args(["/link", "/DLL", "/Brepro", "/INCREMENTAL:NO", "/OPT:REF", "/OPT:ICF"]);
    assert!(cmd.status().expect("compilador da barra").success(), "compilar a guarda da barra");
    let destino = destination.join("media");
    std::fs::create_dir_all(&destino).expect("pasta media");
    std::fs::copy(&dll, destino.join("tungsten_barra.dll")).expect("copiar a guarda da barra");
}

/// A DLL que ajusta o DLSS 5 com o jogo aberto, carregada pelo mod dele: ver `native/dlss5`.
fn dlss5(destination: &std::path::Path, out: &std::path::Path) {
    println!("cargo:rerun-if-changed=native/dlss5");
    let raiz = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let work = out.join("dlss5");
    std::fs::create_dir_all(&work).expect("pasta do DLSS 5");
    let gancho = raiz.join("vendor/minhook/src");
    let destino = destination.join("media/dlss5");
    std::fs::create_dir_all(&destino).expect("pasta media/dlss5");
    for (alvo, nome, hde) in [("x86_64-pc-windows-msvc", "matrix-dlss5.addon64", "hde/hde64.c"), ("i686-pc-windows-msvc", "matrix-dlss5.addon32", "hde/hde32.c")] {
        let work = work.join(&alvo[..4]);
        std::fs::create_dir_all(&work).expect("pasta do DLSS 5");
        let dll = work.join(nome);
        // Sem data dentro (`/Brepro`): a cópia nas pastas dos jogos só muda quando o código muda.
        let mut cmd = cc::Build::new().target(alvo).opt_level(2).debug(false).get_compiler().to_command();
        cmd.current_dir(&work).args(["/nologo", "/O2", "/MT", "/EHsc", "/LD", "/std:c++17", "/utf-8", "/DUNICODE", "/D_UNICODE", "/Brepro"])
            .arg(format!("/I{}", raiz.join("vendor/minhook/include").display())).arg(raiz.join("native/dlss5/matrix_dlss5.cpp"));
        for f in ["buffer.c", "hook.c", "trampoline.c", hde] { cmd.arg(gancho.join(f)); }
        cmd.arg(format!("/Fe:{}", dll.display())).args(["/link", "/DLL", "/Brepro", "/INCREMENTAL:NO", "user32.lib"]);
        assert!(cmd.status().expect("compilador do DLSS 5").success(), "compilar a DLL do DLSS 5");
        std::fs::copy(&dll, destino.join(nome)).expect("copiar a DLL do DLSS 5");
    }
}

/// O quick resume: um projeto Rust à parte (ver `native/retomar/LEIAME.md`), compilado pelo mesmo
/// cargo. Sempre otimizado, em qualquer perfil: ele mede e copia gigabytes.
fn retomar(destination: &std::path::Path, out: &std::path::Path) {
    let raiz = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("native/retomar");
    for nome in ["src", "build.rs", "Cargo.toml", "Cargo.lock", ".cargo/config.toml"] { println!("cargo:rerun-if-changed={}", raiz.join(nome).display()); }
    let saida = out.join("retomar");
    let mut cmd = std::process::Command::new(std::env::var_os("CARGO").unwrap());
    cmd.current_dir(&raiz).args(["build", "--release", "--locked", "--lib", "--bins", "--target", "x86_64-pc-windows-msvc", "--target-dir"]).arg(&saida);
    // Quem manda na compilação dele são os arquivos dele, e não o perfil do Matrix.
    for (nome, _) in std::env::vars_os() {
        let n = nome.to_string_lossy().into_owned();
        if ["CARGO_ENCODED_RUSTFLAGS", "RUSTFLAGS", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER"].contains(&n.as_str()) || n.starts_with("CARGO_CFG_") || n.starts_with("CARGO_FEATURE_") || n.starts_with("CARGO_PROFILE_") { cmd.env_remove(nome); }
    }
    assert!(cmd.status().expect("cargo do quick resume").success(), "compilar o quick resume");
    let destino = destination.join("media/retomar");
    std::fs::create_dir_all(&destino).expect("pasta media/retomar");
    for nome in ["matrix_retomar.dll", "matrix_retomar_host.exe"] {
        std::fs::copy(saida.join("x86_64-pc-windows-msvc/release").join(nome), destino.join(nome)).expect("copiar o quick resume");
    }
}

/// O motor do TrophyNX (GPL), num programa à parte: ver `native/trophynx/LEIAME.md`.
fn trophynx(destination: &std::path::Path, out: &std::path::Path) {
    println!("cargo:rerun-if-changed=native/trophynx");
    let raiz = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("native/trophynx");
    let work = out.join("trophynx");
    std::fs::create_dir_all(&work).expect("pasta do TrophyNX");
    let fontes = raiz.join("upstream/source");
    let mut cmd = cc::Build::new().target("x86_64-pc-windows-msvc").get_compiler().to_command();
    cmd.current_dir(&work).args(["/nologo", "/O2", "/MT", "/EHsc", "/std:c++17", "/utf-8", "/w", "/D_CRT_SECURE_NO_WARNINGS"])
        .arg(format!("/FI{}", raiz.join("compat/compat.h").display()));
    for dir in [raiz.join("compat"), raiz.join("upstream/include"), fontes.clone(), fontes.join("formats")] {
        cmd.arg(format!("/I{}", dir.display()));
    }
    cmd.arg(raiz.join("host.cpp"));
    for dir in [fontes.clone(), fontes.join("formats")] {
        let mut arquivos: Vec<_> = std::fs::read_dir(dir).expect("fontes do TrophyNX").flatten().map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "cpp" || e == "c")).collect();
        arquivos.sort();
        cmd.args(arquivos);
    }
    let exe = work.join("trophynx_host.exe");
    cmd.arg(format!("/Fe:{}", exe.display()));
    assert!(cmd.status().expect("compilador do TrophyNX").success(), "compilar o TrophyNX");
    let destino = destination.join("media/trophynx");
    std::fs::create_dir_all(&destino).expect("pasta do TrophyNX");
    std::fs::copy(&exe, destino.join("trophynx_host.exe")).expect("copiar o TrophyNX");
    /* As listas num arquivo só, no formato do pacote do próprio TrophyNX: o atualizador
     * aceita até 256 arquivos por versão, e elas seriam um terço disso. */
    let mut listas: Vec<_> = std::fs::read_dir(raiz.join("listas")).expect("listas do TrophyNX").flatten().map(|e| e.path()).collect();
    listas.sort();
    let mut pacote = String::from("{\"files\":{");
    for (n, p) in listas.iter().enumerate() {
        let texto = std::fs::read_to_string(p).expect("lista do TrophyNX");
        pacote.push_str(if n == 0 { "\"" } else { ",\"" });
        pacote.push_str(p.file_name().unwrap().to_str().unwrap());
        pacote.push_str("\":\"");
        for c in texto.chars() {
            match c {
                '"' => pacote.push_str("\\\""),
                '\\' => pacote.push_str("\\\\"),
                c if (c as u32) < 0x20 => pacote.push_str(&format!("\\u{:04x}", c as u32)),
                c => pacote.push(c),
            }
        }
        pacote.push('"');
    }
    pacote.push_str("}}");
    std::fs::write(destino.join("listas.json"), pacote).expect("gravar as listas do TrophyNX");
}

fn background_components(destination: &std::path::Path, out: &std::path::Path) {
    use std::path::Path;
    println!("cargo:rerun-if-changed=native/background");
    println!("cargo:rerun-if-changed=vendor/minhook");
    let source = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let generated = out.join("background");
    std::fs::create_dir_all(&generated).expect("background build directory");
    let mut header = String::from("#pragma once\n");
    for (file, array) in [("profiles.txt", "BACKGROUND_PROFILES"), ("protected.txt", "PROTECTED_MARKERS")] {
        let text = std::fs::read_to_string(source.join("native/background").join(file)).unwrap();
        header.push_str(&format!("static const wchar_t* {array}[] = {{\n"));
        for name in text.lines().map(str::trim).filter(|s| !s.is_empty() && !s.starts_with('#')) {
            assert!(name.chars().all(|c| c.is_ascii_alphanumeric() || " ._-".contains(c)));
            header.push_str(&format!("L\"{name}\",\n"));
        }
        header.push_str("};\n");
    }
    std::fs::write(generated.join("policy.generated.h"), header).unwrap();
    for (arch, target, decoder) in [("x64", "x86_64-pc-windows-msvc", "hde64.c"), ("x86", "i686-pc-windows-msvc", "hde32.c")] {
        let work = generated.join(arch);
        let shipping = destination.join("media/background").join(arch);
        std::fs::create_dir_all(&work).unwrap();
        std::fs::create_dir_all(&shipping).unwrap();
        let compiler = cc::Build::new().target(target).get_compiler();
        let compile = |name: &str, files: &[&Path], dll: bool| {
            let output = work.join(name);
            let mut cmd = compiler.to_command();
            cmd.current_dir(&work).args(["/nologo", "/O2", "/MT", "/EHsc", "/std:c++17", "/utf-8", "/DUNICODE", "/D_UNICODE"])
                .arg(format!("/I{}", generated.display())).arg(format!("/I{}", source.join("vendor/minhook/include").display()));
            if dll { cmd.arg("/LD"); }
            for file in files { cmd.arg(file); }
            cmd.arg(format!("/Fe:{}", output.display())).args(["/link", "user32.lib"])
                .arg(format!("/IMPLIB:{}", work.join(format!("{name}.lib")).display()));
            let status = cmd.status().expect("run MSVC background compiler");
            assert!(status.success(), "compiling {arch}/{name}");
            output
        };
        let native = source.join("native/background");
        let minhook = source.join("vendor/minhook/src");
        let dll = compile("vitrine_background.dll", &[
            &native.join("background.cpp"), &minhook.join("buffer.c"), &minhook.join("hook.c"),
            &minhook.join("trampoline.c"), &minhook.join("hde").join(decoder),
        ], true);
        let host = compile("vitrine_background_host.exe", &[&native.join("injector.cpp")], false);
        for binary in [dll, host] { std::fs::copy(&binary, shipping.join(binary.file_name().unwrap())).unwrap(); }
        // Native smoke-test fixtures stay in OUT_DIR and never enter the payload.
        compile("Cuphead.exe", &[
            &native.join("fixture.cpp"), &minhook.join("buffer.c"), &minhook.join("hook.c"),
            &minhook.join("trampoline.c"), &minhook.join("hde").join(decoder),
        ], false);
        compile("xinput1_3.dll", &[&native.join("xinput_fixture.cpp")], true);
    }
}
