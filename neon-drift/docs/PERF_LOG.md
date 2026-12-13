# PERF_LOG — Neon Drift

> **Regra da casa:** nenhuma otimização entra sem número antes/depois. Este
> arquivo é o registro do jogo; as medições da **engine** ficam no
> `docs/PERF_LOG.md` dela e não são repetidas aqui.
>
> **O que é bancada e o que é entrega.** Tudo neste arquivo foi medido em
> `x86_64` com `SDL_VIDEODRIVER=offscreen` — a bancada (R4). O alvo é o
> handheld `aarch64` com KMSDRM. Um número de PC **não** fecha item de entrega;
> serve para atribuir custo a uma peça e para provar que o determinismo não
> mudou. A tabela "o que falta medir" no fim diz o que só o aparelho responde.

## Ambiente

| Item | Valor |
| --- | --- |
| Data | 2026-12-03 |
| CPU/OS | `x86_64`, Linux |
| `rustc` | 1.100.0 (2026-11-09) |
| Driver GL | offscreen, GLES 3.0 (`"gles":3` no `--json`) |
| Engine "antes" | GIOCHI-ENGINE-3D **0.4.0** (commit `88741aa`, vendor antigo) |
| Engine "depois" | GIOCHI-ENGINE-3D **0.5.1** (tag `v0.5.1`) e, desde 03/12/2026, **0.5.4** (tag `v0.5.4`) |

As duas pontas foram **construídas e medidas nesta sessão**, na mesma máquina e
com o mesmo `rustc`: a árvore de antes saiu de `git archive HEAD neon-drift`,
então os números não vêm de memória nem de outra rodada.

## Comandos

```bash
# corrida, 600 quadros, piloto automático, sem áudio
SDL_VIDEODRIVER=offscreen SDL_AUDIODRIVER=dummy \
  ./target/release/giochi-neon-drift --frames 600 --tela corrida --piloto --json --sem-som

# título, mesmos 600 quadros
SDL_VIDEODRIVER=offscreen SDL_AUDIODRIVER=dummy \
  ./target/release/giochi-neon-drift --frames 600 --piloto --json --sem-som
```

Cada linha da tabela é a **mediana de 3 execuções** de 600 quadros, com o mesmo
binário. `ms_cpu` é o custo de CPU por quadro medido pelo próprio jogo (sem
vsync, porque com vsync todo quadro abaixo de 16,7 ms mede 75 fps e esconde a
folga).

## Antes × depois — engine 0.4.0 → 0.5.1

### Corrida (`--tela corrida --piloto`)

| Métrica | 0.4.0 | 0.5.1 | Δ |
| --- | --- | --- | --- |
| `ms_cpu` por quadro | 0,32 | 0,32 | 0 |
| `desenhos` (draw calls) | 60 | 60 | 0 |
| `batches` (malhas estáticas) | 20 | 20 | 0 |
| `malhas` desenhadas | 2 664 | 2 664 | 0 |
| `vertices` | 168 124 | 168 124 | 0 |
| `particulas` | 664 | 664 | 0 |
| `fps` (teto 75) | 75,0 | 75,0 | 0 |
| `recursos` após `destruir` | 0/0/0 | 0/0/0 | 0 |

### Título

| Métrica | 0.4.0 | 0.5.1 | Δ |
| --- | --- | --- | --- |
| `ms_cpu` por quadro | 0,50 | 0,50 | 0 |
| `desenhos` | 61 | 61 | 0 |
| `batches` | 20 | 20 | 0 |
| `malhas` desenhadas | ≈5 950 | ≈5 947 | −3 (animação) |
| `vertices` | ≈181 264 | ≈181 256 | −8 (animação) |
| `recursos` após `destruir` | 0/0/0 | 0/0/0 | 0 |

**Leitura.** A sincronização do `vendor/` foi **neutra em custo**: mesmo número
de chamadas, mesmos vértices, mesmo tempo de CPU dentro do ruído (±0,03 ms). O
ganho da 0.5.1 não é fps — é o que ela passa a oferecer (e o que o jogo pode
consumir sem tocar na engine). Um upgrade que "melhora" o fps de um jogo que já
está limitado por vsync seria sinal de que a medição está errada, não de ganho.

## Orçamento de quadro — onde vão os 0,32 ms

O jogo está **longe** de ser limitado por CPU na bancada: 0,32 ms de 16,7 ms é
1,9 % do orçamento de 60 fps. O que existe é um desenho já agrupado:

| Peça | Chamadas | Como |
| --- | --- | --- |
| cenário imóvel | **20** | `StaticBatchBuilder`/`StaticBatch`, um batch por material |
| carro (lataria) | 1 por carro | `Phong`, que é o único shader com especular |
| vidro, rodas, faróis, lanternas | **4** no total | `draw_instanced`, uma por peça para todos os carros |
| poças de luz no chão | 1 por cor | `draw_instanced_textured`, agrupado por `u_tint` |
| partículas, chuva, motes | 3–4 | atlas + `TexturedInstanced` |

Ou seja: 2 664 malhas desenhadas em 60 chamadas é **44 malhas por chamada**.
Não há batching a ganhar aqui sem trocar `Phong` por uma variante instanciada
com cor por instância — que seria uma sexta adição local ao `vendor/`, com o
custo de sincronização que isso cobra (§ "Cinco adições" no README). Fica
registrado como decisão, não como pendência: o número que a justificaria
(quadro limitado por CPU) não existe neste jogo.

## Orçamento de malhas (A4)

O número que decide se um modelo cabe no Mali-G31 é o que a GPU **subiu**, não o
que o `.obj` declara: o loader triangula quads e duplica vértice por normal.
`--orcamento` mede com `mesh_vertex_count`/`mesh_index_count` da engine, e conta
32 B por vértice (`pos` 3×f32 + `normal` 3×f32 + `uv` 2×f32) mais 4 B por índice
(`u32`).

```bash
SDL_VIDEODRIVER=offscreen ./target/release/giochi-neon-drift --orcamento --mapa circuito
```

| Mapa | Malhas | Vértices | Índices | KiB |
| --- | ---: | ---: | ---: | ---: |
| Avenida Central | 39 | 144 760 | 217 836 | 5 374 |
| Descida da Boavista | 39 | 213 360 | 320 736 | 7 920 |
| **Circuito das Rampas** | 39 | **222 780** | **334 866** | **8 269** |
| Porto Noturno | 39 | 143 292 | 215 634 | 5 320 |
| Salar | 39 | 178 460 | 268 386 | 6 625 |

O total soma cada **buffer** uma vez: as oito malhas vazias de cada mapa apontam
para o mesmo quad, e contá-las oito vezes prometeria 1 KB de GPU que não existe.

O circuito é o pior caso, e quatro malhas respondem por 84 % dele:

| Malha | Vértices | Bytes | O que é |
| --- | ---: | ---: | --- |
| `reflexos` | 74 832 | 2 843 616 | a faixa de reflexo do neon no asfalto |
| `concreto_t` | 37 440 | 1 422 720 | mureta/concreto por material |
| `neon` | 37 428 | 1 422 264 | tubo de neon das bordas |
| `neon_b` | 37 416 | 1 422 180 | segunda cor de neon |

**Portão**: o `gates.sh` mede o circuito e exige **≤ 9 216 KiB** (medido 8 269,
11 % de folga). O portão foi provado: com teto 8 000 KiB ele falha com o número
medido, e volta a passar com o teto real.

**Não houve LOD, e é decisão, não esquecimento.** 8,3 MB é 0,8 % de 1 GB de RAM
compartilhada, o quadro custa 0,32 ms e as quatro malhas grandes são uma
chamada de desenho cada. LOD ou divisão se pagam quando o quadro é limitado por
CPU ou por banda de vértice; nenhum dos dois é o caso. O que a medição impede é
o número crescer sem ninguém ver — para isso serve o portão.

## Overhead do profiler

O jogo compila a engine com a feature `profiling` (contadores de draw calls e
vértices). Medido removendo a feature do `crates/ui-sdl/Cargo.toml` e medindo o
mesmo cenário:

| Build | `ms_cpu` (mediana de 3) | `desenhos` |
| --- | --- | --- |
| com `profiling` | 0,32 | 60 |
| sem `profiling` | 0,31 | 0 (o contador não existe) |

**Custo: ≈0,01 ms por quadro** — 3 % de um quadro de 0,31 ms, e **0,06 % do
orçamento de 60 fps**. A referência da engine é ≤1,1 % em `x86_64`; o jogo está
abaixo dela porque o `desenhos` conta 60 chamadas, não milhares. O contador
paga-se: sem ele, "o batching funciona" volta a ser fé.

### O overlay do F1, medido à parte

O contador acima é o custo dos **contadores**. O overlay que os mostra é
desenho, e custa mais: ele entra com `--botoes-ciclo "baixo;baixo;baixo;a"`
(três toques no direcional até a linha PERFIL, depois A), que é o caminho do
controle — o mesmo que o jogador usa, e não um atalho de teclado.

| Overlay | `ms_cpu` (mediana de 3) | `desenhos` |
| --- | ---: | ---: |
| desligado | 0,50 | 61 |
| ligado | 0,56 | 64 |

**+0,06 ms por quadro e +3 chamadas** — 0,36 % do orçamento de 60 fps, e o preço
de ler o fps, os draw calls e o instancing sem sair do jogo. Ligado o tempo
todo num handheld isso é 0,36 % de bateria; por isso ele nasce desligado.

## Determinismo

O critério do repositório é número, não opinião: o mesmo `--frames N` tem de
reproduzir a mesma simulação.

```console
$ ./giochi-neon-drift --frames 600 --tela corrida --piloto --json --sem-som
s=258.9 x=13.9 z=256.0 volta=1 progresso=259.1 tempo=4.97 gap=-111.7 nitro=31.9
$ ./giochi-neon-drift --frames 600 --tela corrida --piloto --json --sem-som
s=258.9 x=13.9 z=256.0 volta=1 progresso=259.1 tempo=4.97 gap=-111.7 nitro=31.9
```

E, entre as duas versões do `vendor/`, os **mesmos** valores — a troca de engine
não mexeu na física. O passo é fixo (`Relogio` com `TIQUE`), e o número de
`passos` é 599 para 600 quadros nas duas pontas (o primeiro quadro é o estado
inicial).

## Física: as garantias que o A5 pede, com prova de que o teste pega

Dois testes novos em `crates/core/src/piloto.rs`, porque "não cai do chão" e
"não atravessa barreira" só valem medidos:

| Teste | O que mede | Como foi provado que pega o defeito |
| --- | --- | --- |
| `o_carro_nunca_afunda_no_chao` | 6 s de piloto em Boavista (relevo 74 m), Circuito e Salar (rampas), comparando `altura` do carro com `altura_em(s)` **a cada passo** | trocando `altura = altura_pista` por `altura_pista - 0,5`, o teste falha no primeiro passo |
| `o_carro_nao_atravessa_a_mureta` | 20 s acelerando e virando para a direita, exigindo excesso ≤ 0,5 m sobre `meia_largura + 2,2` | desligando `resolver_limites`, o carro chega a 0,60 m além do limite no passo 106 |

E a rede, que no A5/A6 é "se aplicável": o jogo tem LAN host-autoritativa, e
`o_laco_lan_entrega_snapshot_ponta_a_ponta` (em `rede.rs`) sobe **host e cliente
de verdade** na mesma máquina e roda o mesmo caminho do laço de quadro —
`processar`, `passo_host`, `publicar_host`, `aplicar_cliente` — até o cliente
receber o lobby e um snapshot com o carro dele. Prova de que pega o defeito:
desligando a publicação, o teste falha em 5 s com "o cliente não recebeu o
lobby". É o equivalente, no jogo, ao `loopback_smoke` da engine.

O 0,47 m de pior excesso medido no segundo não é folga para atravessar: é a
geometria da curva de nível (um ponto da borda medido num `s` pode estar mais
perto de outro `s` mais estreito), e o passo seguinte recoloca o carro. O que o
teste garante é que o excesso **não cresce**, que é o que separa "encostado" de
"atravessou".

## i18n: o padrão não mudou

O catálogo de texto (`crates/core/src/i18n.rs`) não pode alterar a tela de quem
nunca pediu outra língua. Prova por imagem, `--quadro` a 640×480:

| Comparação | Pixels diferentes |
| --- | --- |
| sem `--idioma` × `--idioma pt` | **0 de 307 200** (md5 igual) |
| `--idioma pt` × `--idioma en` | 3 073 de 307 200 (**1,00 %**) |

O 1 % é exatamente a área de texto (subtítulo, rótulos, dicas e legenda de
controles); a contagem de cores distintas é a mesma (2 331) nas duas imagens, o
que diz que nada saiu do lugar — só o texto mudou.

## Regressão visual: quadro idêntico ao de antes

A prova mais forte de que a troca de engine e o catálogo de texto não mexeram no
que o jogador vê: o **mesmo quadro**, desenhado pelo binário de antes e pelo de
depois, sai byte a byte igual.

```bash
# antes (vendor 0.4.0) e depois (vendor 0.5.1), mesmo comando
SDL_VIDEODRIVER=offscreen ./giochi-neon-drift --quadro q.bmp --tamanho 640x480
SDL_VIDEODRIVER=offscreen ./giochi-neon-drift --quadro q.bmp --tamanho 640x480 --tela corrida --piloto
```

| Quadro | 0.4.0 | 0.5.1 |
| --- | --- | --- |
| título | `34a35203…` | `34a35203…` (**igual**) |
| corrida | `2d6aa862…` | `2d6aa862…` (**igual**) |

Um md5 diferente aqui seria um defeito de regressão disfarçado de upgrade — foi
assim que o `--quadro` já pegou o HUD coberto por `hud_matriz` e o mundo girado
ao contrário.

## aarch64

```bash
export PKG_CONFIG_ALLOW_CROSS=1
export PKG_CONFIG_LIBDIR=$HOME/.cache/giochi-arm64/pkgconfig
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=$HOME/.cache/giochi-arm64/cc-aarch64.sh
export CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc
export RUSTFLAGS="-L $HOME/.cache/giochi-arm64/devlibs -L $HOME/.cache/giochi-arm64/sysroot/usr/aarch64-linux-gnu/lib"
cargo build --release --target aarch64-unknown-linux-gnu -p giochi-neon-drift
```

| Item | 0.4.0 | 0.5.1 |
| --- | --- | --- |
| ELF | ARM aarch64, PIE, stripped | ARM aarch64, PIE, stripped |
| Tamanho | 1 343 976 B | 1 441 176 B (**+7,2 %**) |
| `NEEDED` | `libSDL2`, `libSDL2_image`, `libc`, `libm`, `libgcc_s` | **idêntico** |

O `NEEDED` é o que importa no aparelho: a 0.5.1 não trouxe biblioteca nova. O
crescimento de 6,5 % é código (o snapshot ganhou os módulos de partículas,
animação, UI e física, que ficam atrás de feature e não são linkados).


## Medido no aparelho — Powkiddy X55 (03/12/2026)

Primeira medição com o **binário aarch64 do repositório** rodando no X55 real
(`10.55.0.2`, `giochi-system-x55`, RK3566, Mali-G52 r1 / Panfrost, 1 967 MB).
O binário instalado tinha o mesmo md5 do `bin/` daquele momento
(`0540877e…`; o `bin/` final é `213cbfbf…`, que só difere na correção do
`--so` — o caminho de jogo saiu byte a byte idêntico, verificado), e o aparelho
reportou: `painel 720x1280, rotação Ccw90 (fbcon=rotate:3)`, `GLES 3 em Mali-G52
r1 (Panfrost) (Mesa)`, `instancing ativo`, `gamepad "Giochi Gamepad"`.

### O quadro chega ao painel

```bash
ssh root@$APARELHO 'touch /run/giochi/dev-free-console
  kill <pid do giochi-launcher>
  /user/apps/neon-drift/bin/giochi-neon-drift --quadro /tmp/jogo.bmp --passos 1200 --piloto'
```

BMP de 720×1280, 32 bpp, payload de 3 686 400 B (o esperado): **1 430 cores
distintas, 8,61 % de pixels pretos** (o céu noturno) e brilho médio uniforme nos
quatro quadrantes (24,2 / 23,3 / 20,5 / 26,1) — não há faixa preta, região não
desenhada nem HUD deitado.

### O jogo não está a 59 fps — e a razão não é o jogo

| Configuração | Draw calls | `ms_cpu` | fps |
| --- | ---: | ---: | ---: |
| `--so asfalto` (nenhum draw: malha vazia) | 0 | 0,84–0,90 | **59,6** |
| `--so concreto_t` (1 draw, 37 mil vértices) | 1 | 1,27 | 58,7 |
| `--so neon` (1 draw, 19 mil vértices) | 1 | 1,24 | 59,4 |
| `--so luzes` (1 draw instanciado) | 1 | 1,39 | 59,1 |
| `--so mundo` | 24 | 5,53 | 41,1 |
| corrida completa | 52 | 9,58 | 36,0 |

Três medições fecham o diagnóstico:

| Hipótese | Teste | Resultado |
| --- | --- | --- |
| é fill-rate | `--escala 0.5` (25 % dos pixels) | **34,9 fps** — pior que 1,0; não é fill |
| é vértice | 1 draw de 37 mil vértices × 1 draw de 4 | 1,27 × 1,24 ms; não é vértice |
| é vsync | `--sem-vsync` | 59,4 fps com 0 draws — o swap bloqueia mesmo sem vsync |

O tempo de quadro é **soma**, não sobreposição:

```text
tempo ≈ 16,8 ms (swap/vblank) + 0,17 ms × draw_calls
```

Consequência: com 52 draw calls o quadro leva ~27,8 ms (36 fps), e **59 fps
exigiria zero draw call**. O teto de 59,6 já era documentado como "uma malha só";
o que esta medição acrescenta é que ele é um **custo fixo somado**, e por isso
reduzir 8 draws (60 → 52, as malhas vazias) foi neutro em fps: 1,4 ms previstos
de ganho não apareceram, e o `ms_cpu` ficou idêntico (9,57 → 9,58).

### O que isso significa para a meta do upgrade

**Isto já estava medido no README**, na tabela de desempenho: a fórmula
`1,04 ms + 0,154 ms por desenho + 16,7 ms de flip`, em série, e os 36,6–37,8 fps
do X55. O que esta rodada acrescenta é (a) a confirmação com o binário **1.1.0**
do repositório, (b) o A/B com o **0.4.0** no mesmo aparelho e (c) a separação
fill/vértice por medição, que antes era inferida do tamanho do mapa.

A meta "≥59 fps em KMSDRM no X55" **não é atingível com a cena completa enquanto
o flip somar ao desenho**. Não é um defeito do jogo: `--so asfalto` (zero draws)
mede 59,6. É o flip do KMSDRM desta imagem que não se sobrepõe ao desenho.

Registado como pendência de plataforma em
[`PENDENCIA-PLATAFORMA-FLIP.md`](PENDENCIA-PLATAFORMA-FLIP.md) (R2: o
repositório do sistema é somente leitura, a correção não é feita aqui).

O que **é** nosso e foi feito: as oito malhas vazias deixaram de gastar chamada
(`desenhos` 60 → 52, quadro **byte a byte idêntico**), e o número por material
passou a ser medido por `--orcamento`, no PC e no aparelho.

### A/B com a engine anterior, no mesmo aparelho

O binário 0.4.0 foi construído desta árvore (`git archive HEAD`) e rodado no
mesmo X55, com o mesmo comando:

| Binário | Draw calls | `ms_cpu` | fps |
| --- | ---: | ---: | ---: |
| 0.4.0 (`88741aa`) | 60 | 9,44–9,78 | 36,6 / 36,2 |
| 0.5.1 (este) | 52 | 9,58 | 35,8 / 35,7 / 36,4 |

O upgrade é **neutro também no aparelho** — a sincronização não custou fps. E o
número de antes confirma que o jogo nunca esteve a 59 no X55 com a cena cheia.


## Medido no R35S (03/12/2026)

`giochi-system-r35s` (Game Console R36S, RK3326, Mali-G31, 964 MB), mesma imagem
de sistema, mesmo binário (`md5 213cbfbf…`). Painel **640×480**, `fbcon=rotate`
**ausente** do `/proc/cmdline` (painel já em paisagem, rotação = identidade).

Captura no painel real (`--quadro --passos 1200 --piloto`): BMP 640×480,
**1 101 cores**, 10,60 % de preto, brilho uniforme nos quatro quadrantes
(18,5 / 20,1 / 23,6 / 22,1).

### O teto e a decomposição

| Configuração | draws | `ms_cpu` | fps | ms por quadro |
| --- | ---: | ---: | ---: | ---: |
| `--so asfalto` (0 draws) | 0 | 0,72 | **59,5** | 16,81 |
| `--so carros` | 13 | 3,56 | 51,5 | 19,42 |
| `--so hud` | 13 | 5,61 | 46,2 | 21,65 |
| `--so mundo` | 24 | 5,42 | 36,4 | 27,47 |
| corrida completa | 52 | 12,93 | **30,6** | 32,68 |
| corrida, binário final (2 execuções) | 52 | 12,41 | 31,7 / 31,6 | 31,5 |

A fórmula do X55 vale aqui com outras constantes:
`tempo ≈ 16,8 ms (flip) + ~0,31 ms × draw`. O R35S tem a **CPU mais lenta**
(Cortex-A35), então o `ms_cpu` de 13 ms pesa quase tanto quanto o flip.

| Hipótese | Teste | Resultado |
| --- | --- | --- |
| é vsync | `--sem-vsync` | 30,7 fps (× 30,5) — o swap já bloqueia |
| é fill | `--escala 0.5` | 32,8 fps (× 30,5) — +7 %, não é o gargalo |
| é uniform lookup | código | `Program::location` **já cacheia** `get_uniform_location` |

### A/B com a engine anterior, no mesmo aparelho

| Binário | draws | `ms_cpu` | fps |
| --- | ---: | ---: | ---: |
| 0.4.0 (`88741aa`) | 60 | 12,64–12,87 | 31,3 / 31,2 |
| 0.5.1 (este) | 52 | 12,57–12,67 | 31,5 / 31,7 |

Também neutro, e com oito chamadas a menos.

## Um instrumento de medição que mentia

`--so carros` e `--so hud` não desenhavam nada: as três partes móveis estavam
gateadas em `so.is_none()`, então o comando respondia **0 desenhos e 59,5 fps** —
e uma sessão futura leria isso como "carros são grátis". As partes passaram a
usar a mesma função `quero()` dos materiais, e `--so mundo` continua desenhando
**só** o mundo (é o que separa "o mundo custa" de "o resto custa"). Verificado:
`asfalto`=0, `carros`=13, `hud`=11–13, `mundo`=24, completo=52.

## Proposta à engine (R2) — cor por instância

O que sobra de caro no jogo é **número de draw call**, não vértice:

| Grupo | draws | ms de CPU (R35S) | Por que não dá para juntar hoje |
| --- | ---: | ---: | --- |
| mundo | 24 | 5,42 | um material por malha, por definição |
| carros | 13 | 3,56 | 4 latarias `Phong` (cor por `u_color`) + 4 peças + 4 poças + 1 feixe |
| hud | 11–13 | 5,61 | um `u_color` por chamada, ~1 300 quads de texto |

`draw_instanced` usa **um** `u_color`/`u_tint` para o lote inteiro. Se o
`InstancedRenderer` ganhasse um atributo de cor por instância (vec4, slot 7) e um
`BuiltinShader::InstancedColor`, o custo cairia assim:

- carros: 13 → **5** (uma lataria instanciada com cor por instância, quatro peças,
  e as poças agrupadas por forma em vez de por cor);
- HUD: 11 → **3–4** (um lote por forma de texto em vez de um por cor).

Estimativa pelas medições acima: −0,31 ms × 17 draws ≈ **−5,3 ms** por quadro,
ou seja ~31 → ~36 fps no R35S. Continua longe dos 59, porque o flip sozinho custa
16,8 ms — a meta depende do `GIOCHI-SYSTEM` (ver
[`PENDENCIA-PLATAFORMA-FLIP.md`](PENDENCIA-PLATAFORMA-FLIP.md)).

Isto é **proposta**, não trabalho feito: a engine é somente leitura (R1), e a
mudança precisa de sair do `GIOCHI-ENGINE-3D`. Não foi implementada aqui nem no
`vendor/` — um sexto patch local de shader/instância custaria mais sincronização
do que os 5 ms pagam.


## O defeito que a sonda do `GIOCHI-SYSTEM` expôs: o jogo dormia 13,3 ms por quadro atrasado

A resposta da [`GIOCHI-SYSTEM#20`](https://github.com/xtrempkch-droid/GIOCHI-SYSTEM/issues/20)
mediu no R35S que `draw + swap` é **constante** em 16,7 ms — o SDL2 faz
*pipelining* e o flip **não** é aditivo. Isso contradizia a medição deste
repositório, que via soma. Investigando a contradição, apareceu o culpado — e
não estava na plataforma:

```rust
// crates/core/src/relogio.rs:120, ANTES
if dormir <= 0.0 {
    // chegou tarde
    self.prazo = agora_segundos + self.intervalo;
    dormir = self.intervalo;   // ← dorme 13,3 ms JÁ ESTANDO atrasado
}
```

O relógio de 75 Hz, quando o quadro estourava o orçamento, mandava **dormir um
intervalo inteiro mesmo assim**. Todo quadro mais caro que 13,3 ms pagava
`+13,3 ms` de espera inútil.

O instrumento novo (`ms_sim` e `ms_swap` no `--json`) mostrou a conta fechando
exatamente: `frame = ms_cpu + ms_swap + 13,95 ms` — o "resto" constante em todos
os casos, inclusive com **zero** draw calls.

### Medido no R35S, antes × depois

| Configuração | draws | antes | depois | ganho |
| --- | ---: | ---: | ---: | --- |
| corrida completa | 52 | 30,9 fps (32,4 ms) | **41,6 fps** (24,0 ms) | **+35 %** |
| `--so mundo` | 24 | 36,9 | **46,0** | +25 % |
| `--so carros` | 13 | 52,1 | **59,7** (teto do painel) | +15 % |
| `--so hud` | 12 | 46,2 | **59,7** (teto do painel) | +29 % |
| `--so asfalto` (0 draws) | 0 | 59,5 | 59,8 | — |

Com o relógio correto, grupos que cabem em 16,7 ms **batem no teto do painel**;
a corrida completa ainda não, porque o CPU do desenho é 12,2 ms e o swap
somado continua não se sobrepondo por inteiro neste aparelho.

O teste `quadro_atrasado_nao_dorme` trava o defeito (falha com `dormir =
intervalo`, passa com `dormir = 0`), e `quadro_no_ritmo_dorme_so_o_que_sobra`
garante que quem chega adiantado continua sendo segurado.

**Determinismo preservado**: `--frames 120` continua 119 passos, e os quadros de
título e corrida seguem byte a byte iguais (`34a35203…` / `2d6aa862…`).

### O que este defeito invalidava nos documentos anteriores

A afirmação "o flip do KMSDRM **soma** ao desenho" estava **errada**, e a
fórmula `16,8 ms + k × draws` era o padrão de 13,3 ms somado ao trabalho real.
A [pendência de plataforma](PENDENCIA-PLATAFORMA-FLIP.md) foi corrigida nesse
sentido: a plataforma faz pipelining; o que sobra é o CPU do desenho deste jogo.


## Vendor 0.5.1 → 0.5.4 (03/12/2026)

A cópia foi para a última release estável. O que mudou, medido no PC com o mesmo
comando de 600 quadros:

| Métrica | 0.5.1 | 0.5.4 | Δ |
| --- | ---: | ---: | --- |
| `desenhos` (corrida) | 52 | **42** | −10 (frustum culling) |
| `malhas` desenhadas | 2 656 | **1 754** | −34 % |
| `vertices` | 168 092 | **149 428** | −11 % |
| `ms_cpu` | 0,31 | 0,43 | +0,12 (o teste de frustum custa CPU) |
| fps no R35S | 41,6 | **41,6–41,8** | igual |

O culling **não muda um pixel**: os deltas do `--quadro` são exatamente os mesmos
com e sem `GIOCHI_FORCE_NO_CULLING=1`.

### O delta visual de ±3/255, isolado por bissecte

O `--quadro` deixou de ser byte a byte igual. A causa não foi suposta — foi
reduzida:

| Experimento | Resultado |
| --- | --- |
| `--so neon` (Phong), `--so hud` (flat), `--so postes` (instanciado) | **idênticos** ao 0.5.1 |
| `--so asfalto_t` (texturizado) | 54,86 % dos pixels, delta máximo **3** |
| `textured.vert`/`.frag` revertidos ao corpo da 0.5.1 | **todo o quadro volta a ser idêntico** |

Conclusão: o `v_world_position` que a 0.5.4 passou a emitir no estágio de vértice
muda o arredondamento da interpolação de `v_uv`, e a amostra cai num ponto
sub-texel diferente. Reverter os shaders seria um patch local **não declarado** de
um ficheiro do upstream — pior que o delta —, então os shaders da 0.5.4 ficam.

## O que falta medir (e por que não está aqui)

| Item | Por que não foi medido |
| --- | --- |
| fps do X55 **depois** da correção do relógio | o X55 saiu da bancada; o R35S mediu +35 % (30,9 → 41,6) |
| vblank de 59,6 fps no X55 | é fato do painel, medido antes e citado no README |
| consumo/calor | exige bateria e instrumento no aparelho |

O critério de aceitação do upgrade no aparelho continua sendo: `--quadro` no
painel real, `--json` de uma corrida real e o `giochi-launcher` no ciclo de vida
— nenhum deles é reproduzível por `SDL_VIDEODRIVER=offscreen`.
