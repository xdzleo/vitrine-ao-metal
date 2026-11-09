#!/usr/bin/env bash
# Build de release guiado por perfil de execucao (PGO). E o build das releases.
#
# POR QUE ISTO GANHA MAIS QUE QUALQUER FLAG DE INSTRUCAO: nesta carga o custo e
# dominado por disposicao de codigo, nao por aritmetica. A montagem da tela e
# um percurso de ramos previsiveis escrevendo estruturas pequenas. O que limita
# e o cache de instrucoes e o preditor de saltos, e e exatamente disso que o PGO
# cuida: ele agrupa o caminho quente e afasta o frio.
#
# Medido em 2026-11-08 (rustc 1.99.1, 9800X3D), mediana por montagem:
#   biblioteca     12,3 us sem PGO -> 10,6 us com PGO (-14%)
#   configuracoes   9,7 us sem PGO ->  8,8 us com PGO (-9%)
# znver5, x86-64-v4 e alinhamento de funcoes/blocos em 64 bytes nao ganharam do
# PGO com AVX2 (ver docs/PLANO.md).
#
# Uso:   CARGO_TARGET_DIR='C:\Users\admin\.vt2' scripts/pgo.sh
# Saida: todos os executaveis em $CARGO_TARGET_DIR/release, o vitrine.exe com PGO,
#        e release/vitrine.pgo.json com o SHA-256 dele (o build-installer.py le).
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT="$(pwd)"
TARGET="${CARGO_TARGET_DIR:-$ROOT/target}"
TARGET_U="$(cygpath -u "$TARGET" 2>/dev/null || echo "$TARGET")"
RAW="$TARGET_U/pgo"
WIN_RAW="$(cygpath -m "$RAW" 2>/dev/null || echo "$RAW")"
PROFDATA="$(ls ~/.rustup/toolchains/*/lib/rustlib/*/bin/llvm-profdata.exe 2>/dev/null | head -1)"
CPU="-Ctarget-cpu=x86-64-v3"

if [ -z "$PROFDATA" ]; then
  echo "llvm-profdata ausente. Rode: rustup component add llvm-tools-preview" >&2
  exit 1
fi

echo "1/5  os outros executaveis, sem perfil"
RUSTFLAGS="$CPU" cargo build --release -q --bins

echo "2/5  vitrine.exe instrumentado"
rm -rf "$RAW"
mkdir -p "$RAW"
RUSTFLAGS="$CPU -Cprofile-generate=$WIN_RAW" cargo build --release -q --bin vitrine

echo "3/5  colhendo o perfil na carga real"
# A carga do perfil TEM que ser a de producao: as duas montagens de tela que a
# Vitrine faz a cada quadro (a biblioteca e as configuracoes).
"$TARGET_U/release/vitrine.exe" --bench-layout 30000 >/dev/null
"$TARGET_U/release/vitrine.exe" --bench-settings 3000 >/dev/null

echo "4/5  fundindo o perfil"
"$PROFDATA" merge -o "$RAW/merged.profdata" "$RAW"/*.profraw

echo "5/5  vitrine.exe final"
RUSTFLAGS="$CPU -Cprofile-use=$WIN_RAW/merged.profdata" cargo build --release -q --bin vitrine

SHA="$(sha256sum "$TARGET_U/release/vitrine.exe" | cut -d' ' -f1)"
printf '{"sha256": "%s", "carga": ["--bench-layout 30000", "--bench-settings 3000"]}\n' "$SHA" > "$TARGET_U/release/vitrine.pgo.json"

echo
"$TARGET_U/release/vitrine.exe" --bench-layout 20000
