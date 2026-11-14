# RecompLauncher (código-fonte de referência)

Cópia do código-fonte de https://github.com/elripalda/RecompLauncher, commit `dffd039e895b58b56fabef1ff66a12b1e3609323`
(versão 0.90.0-beta.44), licença GPL-3.0-or-later (ver `LICENSE`).

O que está aqui: `src-tauri/src` (o programa, em Rust), `ui` (a janela: js, css, html e json),
`docs/DEVELOPERS.md` e `docs/LAUNCHER-API.md`. Imagens, fontes, vídeos, empacotamento e
testes ficaram de fora.

Esta pasta NÃO é compilada nem empacotada com o Tungsten. O que o Tungsten usa foi portado para
`src/recomp/`: `achar.rs` (de `install.rs`, `installer.rs`, `own_setup.rs`, `boot.rs`) e
`disco.rs` (de `extract.rs`).

ATENÇÃO À LICENÇA: código GPL-3.0 dentro de um programa distribuído a outras pessoas obriga a
distribuir o programa inteiro sob a GPL, com o código-fonte.
