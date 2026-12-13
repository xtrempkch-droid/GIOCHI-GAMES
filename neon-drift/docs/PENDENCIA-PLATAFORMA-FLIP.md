# Pendência de plataforma: o flip do KMSDRM soma ao desenho

> ## ⚠ Correção de 03/12/2026 — o "aditivo" era **do jogo**, não da plataforma
>
> A resposta da [`GIOCHI-SYSTEM#20`](https://github.com/xtrempkch-droid/GIOCHI-SYSTEM/issues/20)
> mediu no R35S que `draw + swap` é **constante** em 16,7 ms: o SDL2 faz
> *pipelining* e o flip **não** soma ao desenho. Investigando a contradição,
> achei o culpado do lado de cá — `crates/core/src/relogio.rs` mandava
> `sleep(intervalo)` mesmo com o quadro **atrasado**, somando 13,3 ms a todo
> quadro que estourasse o orçamento.
>
> | | antes | depois |
> | --- | ---: | ---: |
> | corrida completa no R35S | 30,9 fps | **41,0 fps** |
> | `--so carros` | 52,1 | **59,7** (teto do painel) |
> | `--so hud` | 46,2 | **59,7** (teto do painel) |
>
> A tabela "tempo ≈ 16,8 ms + 0,17 ms × draw" deste documento estava a medir o
> **nosso sleep**, não o flip. Ela fica abaixo como registro do que se mediu e
> do que se concluiu errado — o §9 do `AGENTS.md` chama a isso "opinião", e o
> erro só apareceu porque a equipa do sistema mediu o mesmo hardware por outro
> caminho.
>
> **O que continua de pé da plataforma:** nenhum pedido desta issue precisa de
> mudança na imagem. A hipótese de rotação por pixel no X55 (painel retrato
> 720×1280) continua **em aberto** — é a única diferença entre os dois aparelhos
> que a medição de cá ainda não separou, e ela não afeta o R35S.



> **Regra R1/R2.** A correção disto **não** é feita neste repositório: o
> KMSDRM desta imagem é do `GIOCHI-SYSTEM`/`GIOCHI-OS`, que são somente leitura
> para nós. Este ficheiro é o **corpo da issue** com o que foi medido.
>
> **Estado: respondida, com a causa encontrada do nosso lado.** A equipa do
> `GIOCHI-SYSTEM` respondeu (a) que não existe hint de KMSDRM para troca
> assíncrona nesta versão, (b) que o `drmModePageFlip` não bloqueia e o
> `ASYNC` já é usado quando o driver anuncia a capability, e (c) que
> `SDL_VIDEO_DOUBLE_BUFFER` **dobra** a espera e não deve ser ligado. Depois
> mediu a sonda no R35S e mostrou `draw + swap` constante — o que levou à
> correção do `relogio.rs` descrita acima. Ver
> [`PERF_LOG.md`](PERF_LOG.md#o-defeito-que-a-sonda-do-giochi-system-expôs-o-jogo-dormia-133-ms-por-quadro-atrasado).
>
> **Nenhum pedido desta issue exige mudança na imagem.** O que sobra para a
> plataforma é só a pergunta aberta da rotação no X55 (ver o topo).
>
> Medido no Powkiddy X55 (`giochi-system-x55`, RK3566, Mali-G52 r1/Panfrost,
> `libmali`→Mesa) e no R35S (`giochi-system-r35s`, RK3326, Mali-G31), 03/12/2026,
> com o binário aarch64 do `neon-drift` 1.1.0 (o mesmo md5 do `bin/` do
> repositório: `213cbfbf…`).
>
> **Não é diagnóstico novo.** O README do `neon-drift` já traz a fórmula
> `1,04 ms + 0,154 ms por desenho + 16,7 ms de flip`, em série, medida antes. O
> que este documento acrescenta é o A/B com a engine 0.4.0 no mesmo aparelho, a
> separação fill/vértice por medição e um critério de aceitação verificável.

## Sintoma

Uma aplicação GLES com **zero** draw calls marca 59,6 fps (X55) e 59,5 (R35S), e
o mesmo quadro com **52** draw calls marca 36 fps no X55 e 30,6 no R35S. O tempo
dos draw calls **soma** ao vblank em vez de correr em paralelo com ele, então
nenhum jogo com conteúdo real alcança os 60 Hz do painel — nos **dois** aparelhos.

## Reprodução

```bash
# no X55, com o launcher parado e /run/giochi/dev-free-console criado
cd /user/apps/neon-drift
./bin/giochi-neon-drift --frames 600 --tela corrida --piloto --json --sem-som | grep -o '"fps":[0-9.]*'
# 36.0

./bin/giochi-neon-drift --frames 200 --tela corrida --piloto --json --sem-som --so asfalto | grep -o '"fps":[0-9.]*'
# 59.6   (asfalto é uma malha vazia neste mapa: 0 draw calls)
```

## Medido

**X55:**

| Configuração | Draw calls | `ms_cpu` | fps | ms por quadro |
| --- | ---: | ---: | ---: | ---: |
| sem desenho (`--so` de malha vazia) | 0 | 0,84 | **59,6** | 16,78 |
| 1 draw (37 mil vértices) | 1 | 1,27 | 58,7 | 17,03 |
| 1 draw instanciado (88 instâncias) | 1 | 1,39 | 59,1 | 16,92 |
| mundo só | 24 | 5,53 | 41,1 | 24,33 |
| corrida completa | 52 | 9,58 | 36,0 | 27,78 |

**R35S:**

| Configuração | Draw calls | `ms_cpu` | fps | ms por quadro |
| --- | ---: | ---: | ---: | ---: |
| sem desenho | 0 | 0,72 | **59,5** | 16,81 |
| `--so carros` | 13 | 3,56 | 51,5 | 19,42 |
| `--so hud` | 13 | 5,61 | 46,2 | 21,65 |
| mundo só | 24 | 5,42 | 36,4 | 27,47 |
| corrida completa | 52 | 12,93 | 30,6 | 32,68 |

- `--sem-vsync` **não** muda o teto: 59,4 fps no X55 e 30,7 no R35S com o mesmo
  número de draws. O bloqueio é do caminho de apresentação, não do intervalo de
  troca pedido pelo EGL.
- `--escala 0.5` (25 % dos pixels de cena) dá **34,9 fps** no X55 (pior que 1,0) e
  **32,8** no R35S (+7 %): o gargalo não é fragment/fill.
- Um draw de 37 mil vértices custa o mesmo que um de 4 (1,27 × 1,24 ms): não é
  processamento de vértice.

Ajuste linear sobre os pontos acima: `tempo ≈ 16,8 ms + 0,17 ms × draws`.

## Causa raiz

`SDL_GL_SwapWindow` no backend KMSDRM desta imagem **não sobrepõe** o desenho do
quadro seguinte ao vblank: a chamada só retorna depois do flip, e o desenho do
quadro N+1 começa a seguir. O sintoma observável é a soma linear acima.

Não é page-flip assíncrono nem double buffering com pipeline. `giochi-engine-3d`
não chama `glFinish` em `end_frame` (só `blit` do upscaler + `swap`), então o
bloqueio está abaixo da aplicação.

> **O que não se sabe.** Se a causa está no `libmali`/`panfrost` da imagem, na
> configuração do SDL2 `KMSDRM` (`SDL_VIDEO_KMSDRM_*`) ou no `direct-to-display`,
> não foi possível separar sem acesso ao `GIOCHI-SYSTEM`. A frase honesta é
> "o flip bloqueia"; o ingrediente exato não foi isolado aqui.

## Impacto

Todos os jogos 3D deste repositório nos dois aparelhos, e qualquer app que
desenhe mais do que um punhado de chamadas:

- `neon-drift`: 36 fps no X55 e **30,6 no R35S** numa corrida (52 draws), onde o
  painel entrega 59,6/59,5 com 0 draws;
- o README já registava o mesmo padrão no R35S: "uma malha só já marca 59,7 fps";
- consequência de produto: a meta de ≥59 fps em KMSDRM é inatingível sem esta
  correção, por mais que o jogo seja otimizado — 59 exigiria **zero** draw call.

## Proposta

1. Verificar, no `GIOCHI-SYSTEM`, se o backend SDL2 KMSDRM está a usar
   `eglSwapInterval(0)` com page flip assíncrono e **dois** buffers de scanout
   (`drmModePageFlip` sem esperar `PAGE_FLIP_EVENT` antes do próximo desenho).
2. Se o `libmali` for o limite, avaliar o caminho `direct-to-display` do SDL2
   (`SDL_VIDEO_KMSDRM_...`) ou o `drmModeAtomicCommit` com `ATOMIC_NONBLOCK`.
3. Critério de aceitação, medível com o binário deste repositório:
   `--frames 600 --tela corrida --piloto --json --sem-som` deve passar de
   36 fps (X55) e 30,6 (R35S) para ≥55 fps **sem** mudar uma linha do jogo.

## Como verificar depois da correção

```bash
./bin/giochi-neon-drift --frames 600 --tela corrida --piloto --json --sem-som
# esperado: "fps": >=55 nos dois aparelhos
./bin/giochi-neon-drift --frames 200 --tela corrida --piloto --json --sem-som --so asfalto
# continua 59.5-59.6 (o teto do painel); o que muda é o primeiro número
```
