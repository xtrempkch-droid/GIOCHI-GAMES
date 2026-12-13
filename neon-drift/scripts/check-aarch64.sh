#!/usr/bin/env bash
# `cargo check` para o alvo de entrega, aarch64-unknown-linux-gnu.
#
# É o portão rápido: pega o que compila em x86_64 e não compila em ARM (tamanho
# de ponteiro, `c_char` com sinal, crates que só têm build script para x86), sem
# pagar o link de um release inteiro. O link de verdade é
# `scripts/build-aarch64.sh`.
#
# O `pkg-config` cruzado vem do cache que o README descreve; sem ele o `sdl2` do
# sistema não é encontrado e o erro é "SDL2 not found", que não fala de
# arquitetura. Se o cache não existir, o script **avisa e sai em 77** (skip do
# automake): em CI sem toolchain cruzada isso não é falha do código, e
# `OBRIGAR=1` transforma o skip em erro.
set -u

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$RAIZ" || exit 1

CACHE="${GIOCHI_ARM64_CACHE:-$HOME/.cache/giochi-arm64}"

if [ ! -d "$CACHE/pkgconfig" ] || [ ! -x "$CACHE/cc-aarch64.sh" ]; then
    echo "check-aarch64: sem toolchain cruzada em $CACHE" >&2
    echo "  (ver README, 'compilar para o aparelho'; OBRIGAR=1 transforma isto em erro)" >&2
    if [ "${OBRIGAR:-0}" = "1" ]; then
        exit 1
    fi
    exit 77
fi

if ! rustup target list --installed 2>/dev/null | grep -qx 'aarch64-unknown-linux-gnu'; then
    echo "check-aarch64: alvo aarch64-unknown-linux-gnu não instalado" >&2
    echo "  rustup target add aarch64-unknown-linux-gnu" >&2
    if [ "${OBRIGAR:-0}" = "1" ]; then
        exit 1
    fi
    exit 77
fi

export PKG_CONFIG_ALLOW_CROSS=1
export PKG_CONFIG_LIBDIR="$CACHE/pkgconfig"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$CACHE/cc-aarch64.sh"
export CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc
export RUSTFLAGS="-L $CACHE/devlibs -L $CACHE/sysroot/usr/aarch64-linux-gnu/lib"

cargo check --workspace --target aarch64-unknown-linux-gnu --all-targets
