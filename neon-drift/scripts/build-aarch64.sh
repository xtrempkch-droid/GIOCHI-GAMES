#!/usr/bin/env bash
# Build de entrega: aarch64-unknown-linux-gnu, com verificação do artefato.
#
# Não basta o `cargo build` dizer "Finished": o que fecha um item é o **ELF** ser
# ARM aarch64 e o `NEEDED` continuar sendo só o que a imagem do aparelho tem.
# Um link que caia no `ld` do host produz um x86_64 disfarçado de release, e o
# sintoma no aparelho é "Exec format error" — que não fala de arquitetura.
#
# Uso:
#   scripts/build-aarch64.sh              # build + verificação
#   scripts/build-aarch64.sh --instalar   # e copia (stripado) para bin/
set -u

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$RAIZ" || exit 1

INSTALAR=0
for arg in "$@"; do
    case "$arg" in
        --instalar) INSTALAR=1 ;;
        -h|--ajuda)
            sed -n '2,16p' "$0"
            exit 0
            ;;
        *)
            echo "argumento desconhecido: $arg" >&2
            exit 2
            ;;
    esac
done

CACHE="${GIOCHI_ARM64_CACHE:-$HOME/.cache/giochi-arm64}"
if [ ! -d "$CACHE/pkgconfig" ] || [ ! -x "$CACHE/cc-aarch64.sh" ]; then
    echo "build-aarch64: sem toolchain cruzada em $CACHE" >&2
    exit 1
fi

export PKG_CONFIG_ALLOW_CROSS=1
export PKG_CONFIG_LIBDIR="$CACHE/pkgconfig"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$CACHE/cc-aarch64.sh"
export CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc
export RUSTFLAGS="-L $CACHE/devlibs -L $CACHE/sysroot/usr/aarch64-linux-gnu/lib"

BINARIO="target/aarch64-unknown-linux-gnu/release/giochi-neon-drift"

cargo build --release --target aarch64-unknown-linux-gnu -p giochi-neon-drift || exit 1

# 1) O ELF tem de ser ARM aarch64. `file` é o mesmo comando do README.
DESCRICAO="$(file -b "$BINARIO")"
case "$DESCRICAO" in
    *"ARM aarch64"*) echo "ELF: $DESCRICAO" ;;
    *)
        echo "build-aarch64: o binário NÃO é ARM aarch64: $DESCRICAO" >&2
        exit 1
        ;;
esac

# 2) O `NEEDED` tem de ser só o que a imagem traz: SDL2 (+_image), libc, libm,
#    libgcc_s. Uma biblioteca nova é uma dependência que falta no aparelho.
PERMITIDAS='^(libSDL2(-2\.0\.so\.0|_image-2\.0\.so\.0)|libc\.so\.6|libm\.so\.6|libgcc_s\.so\.1)$'
ESTRANHAS="$(aarch64-linux-gnu-objdump -p "$BINARIO" \
    | awk '/NEEDED/ {print $2}' \
    | grep -Ev "$PERMITIDAS" || true)"
if [ -n "$ESTRANHAS" ]; then
    echo "build-aarch64: dependências fora do contrato:" >&2
    printf '  %s\n' $ESTRANHAS >&2
    exit 1
fi
echo "NEEDED: $(aarch64-linux-gnu-objdump -p "$BINARIO" | awk '/NEEDED/ {print $2}' | tr '\n' ' ')"

TAMANHO="$(stat -c %s "$BINARIO")"
echo "tamanho: $TAMANHO B"

if [ "$INSTALAR" = "1" ]; then
    cp "$BINARIO" bin/giochi-neon-drift
    # O `strip` do host não lê ELF ARM ("Impossível reconhecer a arquitectura"),
    # e o perfil de release do jogo já leva `strip = true`. Se a ferramenta
    # cruzada existir, ela confirma; se não, o arquivo já saiu stripado do cargo
    # e o script não inventa um passo que não roda.
    if command -v aarch64-linux-gnu-strip >/dev/null 2>&1; then
        aarch64-linux-gnu-strip bin/giochi-neon-drift
    fi
    echo "instalado: bin/giochi-neon-drift ($(stat -c %s bin/giochi-neon-drift) B)"
fi
