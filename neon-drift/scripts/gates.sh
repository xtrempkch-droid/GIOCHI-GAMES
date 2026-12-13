#!/usr/bin/env bash
# Portões de qualidade do neon-drift.
#
# Existe porque "rodei os testes" e "os testes do jogo passam" são afirmações
# diferentes quando metade do jogo é um crate sem SDL e a outra metade só se
# prova com GL. Este script roda o que é verificável **nesta máquina**, na
# ordem em que quebra mais cedo:
#
#   1. build do workspace (inclui os testes e o build.rs)
#   2. testes (core sem SDL + ui-sdl)
#   3. documentação (rustdoc, com `-D warnings`)
#   4. smoke headless determinístico (`--frames N` duas vezes, mesmo resultado)
#   5. aarch64 — o alvo de entrega (pulado com SKIP_ARM64=1)
#   6. fmt/clippy — **relatório** por padrão, portão com ESTRITO=1
#
# Por que fmt/clippy são relatório e não portão:
#
# a árvore já tinha 229 hunks de rustfmt e ~40 avisos de clippy **antes** deste
# trabalho, e corrigi-los de passagem seria uma mudança de 28 arquivos no meio
# de outra tarefa. O script conta e imprime os dois números a cada rodada para a
# dívida não apodrecer em silêncio; no dia em que o número for zero, troque o
# padrão para ESTRITO=1.
#
# Uso:
#   scripts/gates.sh                # portões verdes, lint como relatório
#   scripts/gates.sh --estrito      # fmt/clippy também derrubam
#   SKIP_ARM64=1 scripts/gates.sh   # iteração sem toolchain aarch64
set -u

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$RAIZ" || exit 1

ESTRITO="${ESTRITO:-0}"
for arg in "$@"; do
    case "$arg" in
        --estrito) ESTRITO=1 ;;
        -h|--ajuda)
            sed -n '2,30p' "$0"
            exit 0
            ;;
        *)
            echo "argumento desconhecido: $arg" >&2
            exit 2
            ;;
    esac
done

FALHAS=0
passo() { printf '\n\033[1m== %s\033[0m\n' "$1"; }
ok()    { printf '   ok: %s\n' "$1"; }
falha() { printf '   \033[31mFALHOU: %s\033[0m\n' "$1"; FALHAS=$((FALHAS + 1)); }

passo "1/6 build (workspace, todos os alvos)"
if cargo build --workspace --all-targets 2>&1 | tail -5; then
    ok "build"
else
    falha "build"
fi

passo "2/6 testes"
if cargo test --workspace 2>&1 | tee /tmp/gates-testes.log | grep -E "^test result" ; then
    if grep -qE "^test result: FAILED" /tmp/gates-testes.log; then
        falha "testes"
    else
        ok "testes"
    fi
else
    falha "testes (não compilou)"
fi

passo "3/6 documentação"
if RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps 2>&1 | tail -3; then
    ok "rustdoc sem avisos"
else
    falha "rustdoc"
fi

passo "4/6 smoke headless determinístico (--frames 120)"
CORRIDA_1="$(SDL_VIDEODRIVER=offscreen SDL_AUDIODRIVER=dummy \
    ./target/debug/giochi-neon-drift --frames 120 --tela corrida --piloto --json --sem-som 2>/dev/null)"
CORRIDA_2="$(SDL_VIDEODRIVER=offscreen SDL_AUDIODRIVER=dummy \
    ./target/debug/giochi-neon-drift --frames 120 --tela corrida --piloto --json --sem-som 2>/dev/null)"
# A comparação é da **simulação**, não do JSON inteiro: `segundos`, `fps` e
# `ms_cpu` medem o relógio da máquina e mudam a cada execução por definição.
# Comparar o JSON inteiro daria "divergiu" sempre — foi o que aconteceu na
# primeira versão deste script, e é o mesmo erro que o teste de ida-e-volta do
# `giochi-net` cometeu ao só usar coordenadas positivas (§9 do AGENTS.md).
simulacao() {
    printf '%s' "$1" | sed -n 's/.*"passos":\([0-9]*\).*/passos=\1/p'
    printf '%s' "$1" | sed -n 's/.*"s":\([-0-9.]*\).*/s=\1/p'
    printf '%s' "$1" | sed -n 's/.*"x":\([-0-9.]*\).*/x=\1/p'
    printf '%s' "$1" | sed -n 's/.*"z":\([-0-9.]*\).*/z=\1/p'
    printf '%s' "$1" | sed -n 's/.*"volta":\([0-9]*\).*/volta=\1/p'
    printf '%s' "$1" | sed -n 's/.*"progresso":\([-0-9.]*\).*/progresso=\1/p'
    printf '%s' "$1" | sed -n 's/.*"tempo":\([-0-9.]*\).*/tempo=\1/p'
    printf '%s' "$1" | sed -n 's/.*"nitro":\([-0-9.]*\).*/nitro=\1/p'
}
if [ -z "$CORRIDA_1" ]; then
    falha "smoke: nenhuma saída no stdout"
elif [ "$(simulacao "$CORRIDA_1")" != "$(simulacao "$CORRIDA_2")" ]; then
    falha "smoke: duas execuções de --frames 120 divergiram na simulação"
else
    # Mesmo número de passos é o que prova o passo fixo; `s` é a simulação.
    PASSOS="$(printf '%s' "$CORRIDA_1" | sed -n 's/.*"passos":\([0-9]*\).*/\1/p')"
    if [ "$PASSOS" = "119" ]; then
        ok "determinístico (599 para 600 quadros; aqui 119 para 120)"
    else
        falha "smoke: passos=$PASSOS, esperado 119"
    fi
    # Zero recurso depois de destruir: vazamento de GPU apareceria aqui.
    if printf '%s' "$CORRIDA_1" | grep -q '"recursos":{"malhas":0,"texturas":0,"shaders":0}'; then
        ok "sem vazamento de GPU"
    else
        falha "smoke: recursos restantes após destruir"
    fi
fi

# ── orçamento de malhas (A4) ──────────────────────────────────────
# O mapa mais pesado é medido de propósito: um teto medido no mapa leve não
# pega um `reflexos` que dobrou de tamanho no circuito. Teto de 9 216 KiB com
# o medido em 8 272 KiB: 11 % de folga, o bastante para um ajuste de traçado e
# pouco para uma malha duplicada por engano.
ORCAMENTO="$(SDL_VIDEODRIVER=offscreen SDL_AUDIODRIVER=dummy \
    ./target/debug/giochi-neon-drift --frames 1 --mapa circuito --json --sem-som 2>/dev/null)"
GPU_KB="$(printf '%s' "$ORCAMENTO" | sed -n 's/.*"gpu":{"malhas":[0-9]*,"vertices":[0-9]*,"indices":[0-9]*,"kb":\([0-9]*\)}.*/\1/p')"
GPU_VERTICES="$(printf '%s' "$ORCAMENTO" | sed -n 's/.*"gpu":{"malhas":[0-9]*,"vertices":\([0-9]*\).*/\1/p')"
if [ -z "$GPU_KB" ] || [ -z "$GPU_VERTICES" ] || [ "$GPU_VERTICES" = "0" ]; then
    falha "orçamento: o --json não trouxe gpu.vertices/kb (contador quebrado)"
elif [ "$GPU_KB" -gt 9216 ]; then
    falha "orçamento: $GPU_KB KiB no circuito, teto é 9 216 KiB"
else
    ok "orçamento de malhas: $GPU_KB KiB no circuito (teto 9 216)"
fi

passo "5/6 aarch64 (o alvo de entrega)"
if [ "${SKIP_ARM64:-0}" = "1" ]; then
    printf '   pulado (SKIP_ARM64=1)\n'
elif "$RAIZ/scripts/check-aarch64.sh"; then
    ok "check aarch64"
else
    falha "check aarch64"
fi

passo "6/6 fmt e clippy (relatório por padrão)"
FMT_HUNKS="$(cargo fmt --check 2>&1 | grep -c '^Diff in')"
CLIPPY_AVISOS="$(cargo clippy --workspace --all-targets 2>&1 | grep -cE '^warning: [a-z]')"
printf '   rustfmt: %s hunk(s) pendente(s) · clippy: %s aviso(s)\n' "$FMT_HUNKS" "$CLIPPY_AVISOS"
if [ "$ESTRITO" = "1" ]; then
    [ "$FMT_HUNKS" = "0" ] && ok "rustfmt" || falha "rustfmt"
    [ "$CLIPPY_AVISOS" = "0" ] && ok "clippy" || falha "clippy"
else
    printf '   (portão com ESTRITO=1; hoje é dívida anterior a este trabalho)\n'
fi

printf '\n'
if [ "$FALHAS" -eq 0 ]; then
    printf '\033[32mgates: tudo verde\033[0m\n'
    exit 0
fi
printf '\033[31mgates: %s falha(s)\033[0m\n' "$FALHAS"
exit 1
