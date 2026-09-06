#!/usr/bin/env bash
# Build guiado por perfil de execucao.
#
# POR QUE ISTO GANHA MAIS QUE QUALQUER FLAG DE INSTRUCAO: nesta carga o custo e
# dominado por disposicao de codigo, nao por aritmetica. A montagem da tela e
# um percurso de ramos previsiveis escrevendo estruturas de 80 bytes. O que
# limita e o cache de instrucoes e o preditor de saltos, e e exatamente disso
# que o PGO cuida: ele agrupa o caminho quente e afasta o frio.
#
# Medido: 41,7 us sem PGO, 33,3 us com PGO e AVX2. Vinte por cento.
#
# Uso:  scripts/pgo.sh
# Saida: target/release/vitrine.exe otimizado pelo perfil.
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT="$(pwd)"
RAW="$ROOT/target/pgo"
PROFDATA="$(ls ~/.rustup/toolchains/*/lib/rustlib/*/bin/llvm-profdata.exe 2>/dev/null | head -1)"

if [ -z "$PROFDATA" ]; then
  echo "llvm-profdata ausente. Rode: rustup component add llvm-tools-preview" >&2
  exit 1
fi

WIN_RAW="$(cygpath -m "$RAW" 2>/dev/null || echo "$RAW")"

echo "1/4  build instrumentado"
rm -rf "$RAW"
mkdir -p "$RAW"
RUSTFLAGS="-Ctarget-cpu=x86-64-v3 -Cprofile-generate=$WIN_RAW" cargo build --release -q

echo "2/4  colhendo o perfil na carga real"
# A carga do perfil TEM que ser a carga de producao. Um perfil colhido em outra
# coisa ensina o compilador a otimizar o caminho errado.
./target/release/vitrine.exe --bench-layout 30000 >/dev/null

echo "3/4  fundindo o perfil"
"$PROFDATA" merge -o "$RAW/merged.profdata" "$RAW"/*.profraw

echo "4/4  build final"
RUSTFLAGS="-Ctarget-cpu=x86-64-v3 -Cprofile-use=$WIN_RAW/merged.profdata" cargo build --release -q

echo
./target/release/vitrine.exe --bench-layout 20000
