# GIOCHI DEFENDER

Tower defense espacial 3D *low-poly*: um asteroide no centro, cubos hostis
chegando de todas as direções, e uma câmera orbital para mirar.

Roda sobre a **GIOCHI-ENGINE** (SDL2/KMSDRM) e a **GIOCHI-ENGINE-3D** (GLES 2.0
sobre EGL), ambas consumidas de um snapshot local em `vendor/`.

> **Alvo: handheld — não é um jogo de PC** (regra **R4** do
> [`AGENTS.md`](../AGENTS.md#41-r4--alvo-handheld-não-pc)). O binário versionado é
> `aarch64` com KMSDRM e joga-se no controle, na mão; o `x86_64` é **bancada** de
> medição e de teste sem ecrã — serve para `cargo test` e para o quadro
> offscreen, nunca para entregar.

## Estado

**Os nove blocos do plano estão fechados (1a–3c)** — arena com iluminação
direcional, câmera orbital, inimigos voando para o centro, **tiro** com mira no
centro da tela, **HUD** (vida, onda, pontos, `+100`, clarão de dano), **som
sintetizado** em cinco efeitos, **tremor de câmera** no dano, e **telas** de
menu, vitória e derrota com reinício.

O jogo tem começo, meio e fim: `INICIAR` no menu, ondas por cota de abates
(8, 12, 16), vitória ao cumprir as três, e `R` para recomeçar. Cada onda é mais
dura que a anterior — spawn mais rápido, cubos mais velozes e mais de um por vez
(1/2/3) —, e isso foi **medido** com um piloto automático, não estimado.

O snapshot da engine em `vendor/` é a **0.5.4** (tag `v0.5.4`, commit `9eddac0`),
sincronizada em 03/12/2026 — salto de duas minor (0.3.1 → 0.5.4) que **não exigiu
uma linha de código no jogo**: os 331 testes passaram à primeira. O único ajuste
foi no manifesto do `vendor/`, que fixava `glam` 0.29 e `glow` 0.14; o código da
0.5.4 chama a API do `glam` 0.34. Nenhuma correção local no código da engine. O plano dos nove
blocos está em [`PROGRESS.md`](PROGRESS.md); ideias fora de escopo, em
[`IDEAS.md`](IDEAS.md).

Medido no aparelho (X35H, 640×480, Mali-G52): **49,3 fps com 15 cubos**, com
4,72 ms de trabalho por quadro — o teto é o painel, não o jogo. A mira custa
**0,19 ms** e **220 px** nos três tamanhos testados; a HUD custa **0,54 ms** e
sai em **2 chamadas** de desenho. O áudio custa **0,06 ms** por quadro (só é
chamado no evento) e **não pediu biblioteca nova**: o `NEEDED` continua com as
mesmas cinco.

Quadro do aparelho com a HUD em
[`docs/imagens/giochi-defender-hud-x35h.png`](../../../docs/imagens/giochi-defender-hud-x35h.png),
e sem ela em
[`docs/imagens/giochi-defender-x35h.png`](../../../docs/imagens/giochi-defender-x35h.png).

## Como rodar

```bash
cargo run --release
```

- **mouse** — orbita a câmera
- **botão esquerdo do mouse / `RB` / `A` do controle** — atira
- **som** — cinco efeitos gerados em código: tiro, abate, dano, onda e fim. Não
  há `.wav` no pacote.
- **teclas de volume** — mudam o `Master` do ALSA (o volume do sistema) em
  passos de 5 %, e o valor persiste em `/user/.config/giochi/volume`.
- **direcional / WASD** — orbita a câmera e navega o menu
- **`1` / `2` / `3`** — escolhe a arma (pulsar, leque, morteiro); **`Q`** cicla
- **`A` / `Enter` / `Espaço`** — confirma (no menu e no fim)
- **`B` do controle / `Backspace`** — volta: do jogo ao menu, do fim ao menu
- **`R`** — recomeça a partida, do jogo ou do fim
- **`START`** — volta ao menu durante a partida
- **`R1`** — atira

O controle é lido de **`/dev/input`**, não pela API de gamepad do SDL: os
handhelds usam driver próprio, e o SDL os mapeia por um GUID nulo
(`Bus=0000 Vendor=0000 Product=0000`) sem garantia de qual botão é qual. Os nomes
vêm do `/etc/giochi/buttons.map` do sistema, porque o mesmo símbolo lógico (`a`)
aponta para `BTN_EAST` no R35S e `BTN_SOUTH` no X55.

## Modos, mapas e armas

```bash
giochi-defender --modo facil      # camera no dobro da distancia, cubos 10% mais lentos
giochi-defender --modo medio      # camera 75% mais longe (padrao)
giochi-defender --modo dificil    # a camera de sempre, cubos 15% mais rapidos
giochi-defender --mapa estacao    # asteroide (padrao) | estacao | lua
giochi-defender --arma leque      # pulsar (padrao) | leque | morteiro
```

No aparelho as mesmas escolhas ficam no menu: `MODO` e `MAPA` respondem ao `←`/`→`
e o `A` inicia. A arma se troca em jogo, com `1`/`2`/`3` no teclado — é onde o
jogador descobre que precisa de outra.

| Modo | Câmera | Vitórias do piloto | Vidas |
| --- | --- | --- | --- |
| fácil | 18,00 | 20/20 | 4,8 |
| médio | 15,75 | 12/20 | 2,8 |
| difícil | 9,00 | 3/20 | 0,2 |

Medido com 20 partidas por modo. O médio reproduz o balanço do bloco 3b.

| Arma | Cadência | Alvos | Pontos |
| --- | --- | --- | --- |
| pulsar | 0,15 s | 1 | 100 |
| leque | 0,45 s | 3 (cone) | 80 |
| morteiro | 0,70 s | 8 (raio de 3,2 m) | 120 |

O evdev é **autoritativo quando acha dispositivo**. O gamepad do SDL fica como
reserva para quando não há `/dev/input` utilizável (PC sem controle), e nesse caso
as bordas são derivadas do nível.

O som do jogo **segue o volume do sistema**: o jogo nunca mexe no próprio mixer,
então quem escala a saída é o `Master` do ALSA.

A HUD mostra **VIDA** (cinco marcadores que se apagam), **ONDA n/3** e
**PONTOS** no topo. Cada abate nasce como `+100` no ponto do impacto, o dano no
asteroide acende as bordas de vermelho, e a partida termina com o aviso e o
placar no centro.
- **roda do mouse** — aproxima/afasta (5 a 15 unidades) — **sem equivalente no
  controle** (ver a pendência abaixo)
- **setas / WASD** — orbita sem mouse (bancada)
- **analógico direito** — orbita no controle
- **ESC** — sai (no controle, `B` a partir do menu)

> **Pendência R4 (registrada, não corrigida):** o `camera.zoom` só é chamado por
> `entrada.mouse().wheel_delta()` (`src/main.rs:893`). O direcional e o analógico
> direito orbitam, mas **não aproximam**: num handheld a distância da câmera fica
> travada. A correção óbvia é dar o zoom a um par de botões livres (ombros) — e
> isso muda o mapa documentado, então fica registrado antes de ser feito.

O tiro é um raio do centro da tela na direção da câmera, e acerta o **primeiro**
cubo no caminho: um cubo atrás do asteroide não é atingido por acidente. A folga
de mira é de 10 % do cubo, para o abate não acontecer com a mira fora dele.

## Como medir sem tela

As opções existem porque "abriu a janela" e "desenhou o asteroide" são
afirmações diferentes, e num console por SSH não há como olhar a tela:

```bash
# 3 quadros, sem janela, gravando o último em BMP
SDL_VIDEODRIVER=offscreen cargo run -- --frames 3 --quadro /tmp/defender.bmp

# a mesma cena de outro ângulo (dois quadros têm de DIFERIR)
SDL_VIDEODRIVER=offscreen cargo run -- --frames 3 --yaw 90 --quadro /tmp/y90.bmp

# adianta a partida para capturar cubos no ar (sem esperar na tela)
SDL_VIDEODRIVER=offscreen cargo run -- --frames 3 --simular 6 --quadro /tmp/cubos.bmp

# três abates, sem dedo no aparelho
SDL_VIDEODRIVER=offscreen cargo run -- --alvo 3 --atirar --frames 30

# mede o intervalo entre quadros e o trabalho de submissão, com o pool cheio
SDL_VIDEODRIVER=offscreen cargo run --release -- --inimigos 15 --benchmark 300

# outro tamanho de painel (o layout é proporcional, a mira NÃO muda de tamanho)
SDL_VIDEODRIVER=offscreen cargo run -- --tela 800x600 --quadro /tmp/q600.bmp

# os três efeitos da HUD acesos, sem precisar jogar
SDL_VIDEODRIVER=offscreen cargo run -- --demo-hud --frames 3 --quadro /tmp/hud.bmp

# a HUD de uma partida perdida, sem esperar 45 s na tela
SDL_VIDEODRIVER=offscreen cargo run -- --simular 45 --frames 2 --quadro /tmp/fim.bmp

# a câmera sacudida, sem esperar um cubo acertar o asteroide
SDL_VIDEODRIVER=offscreen cargo run -- --tremor --frames 5 --quadro /tmp/tremor.bmp

# toca os cinco efeitos e sai — é assim que se testa som no aparelho por SSH
SDL_VIDEODRIVER=kmsdrm ./giochi-defender --testar-som

# aplica 40% no Master do ALSA pelo mesmo caminho das teclas de volume
SDL_VIDEODRIVER=kmsdrm ./giochi-defender --volume 40

# as quatro telas, cada uma sem tocar no controle
SDL_VIDEODRIVER=offscreen cargo run -- --tela-inicial menu --frames 3 --quadro /tmp/m.bmp
SDL_VIDEODRIVER=offscreen cargo run -- --tela-inicial vitoria --frames 3 --quadro /tmp/v.bmp

# as transições de verdade: eventos vão para a fila do SDL, não para o estado
SDL_VIDEODRIVER=offscreen cargo run -- --tela-inicial menu --teclas a --frames 8
SDL_VIDEODRIVER=offscreen cargo run -- --tela-inicial derrota --teclas r --frames 8

# o balanceamento: um piloto com limites humanos joga cinco partidas
cargo run --release -- --balanceamento

# o que o controle manda: separa "o botão não chega" de "chega e o app ignora"
./giochi-defender --espiar-input 15

# empacotar como a loja entrega, e instalar no aparelho
node ../../../scripts/empacotar.mjs app/jogos/giochi-defender
bash ../../../scripts/aparelho.sh instalar-pacote ../../../dist/pacotes/giochi-defender.giochi
```

`--alvo N` planta N cubos no eixo da câmera a distâncias seguras (fora da esfera
de colisão do asteroide — plantar dentro dele faria o cubo ser despawnado como
dano) e `--atirar` mantém o gatilho apertado, com o cooldown dando a cadência.
É o mesmo caminho `Partida::atirar` do laço de produção, não uma cópia.

`--sem-mira`, `--sem-hud` e `--sem-som` tiram as três camadas, cada uma por si —
é o que permite medir o custo de cada uma (a HUD custa 0,54 ms, a mira 0,19 ms
e o som 0,06 ms no X35H). `--demo-hud` acende os três efeitos da HUD na abertura
e `--tremor` arma o tremor do dano, porque provar as duas coisas exigiria
acertar (ou levar) um cubo com o dedo no aparelho.

`--benchmark` imprime mediana, p50/p95/p99 e o pior quadro, além do **trabalho
de submissão** e a fração que ele ocupa do intervalo — é essa fração que diz se
o gargalo é o jogo (perto de 1) ou o painel (perto de 0). No aparelho ela é 0,13.

Custo de simulação puro, sem GL:

```bash
cargo bench --bench frame_time
```

`--semente N` troca o sorteio das posições; o padrão é fixo para a captura ser
reproduzível.

O BMP é de 32 bits sem compressão, escrito pelo próprio jogo: o `SDL2_image` da
imagem do aparelho é compilado sem `libpng` (AGENTS.md §24), e um codificador de
PNG para uma captura que o PC converte em um segundo seria peso sem retorno.

### A capa é um quadro do jogo

`capa.png` (320×320) não é arte à parte: é uma captura do próprio jogo no
instante de um abate, e o comando que a gera está abaixo. Duas execuções dão o
mesmo md5, então trocar a cena quebra a capa de forma visível em vez de silenciosa.

```bash
SDL_VIDEODRIVER=offscreen ./target/release/giochi-defender \
  --tela 320x320 --distancia 4.8 --pitch 21 --yaw 8 \
  --inimigos 15 --simular 3.0 --alvo 1 --atirar --frames 45 --quadro /tmp/capa.bmp
```

## Requisitos

| Item | Versão | Observação |
| --- | --- | --- |
| Rust | 1.82+ | piso da engine |
| SDL2 | 2.0.14+ | por `pkg-config` (`sdl2-system`, o padrão) |
| EGL / GLES 2.0 | — | Mesa ou o driver do SoC |
| `libSDL2_mixer` | — | a engine 2D a usa no `AudioSystem`; **é dependência de carga** (sem ela o processo não sobe) |

Sem `pkg-config` de SDL2, compile o SDL2 do código-fonte:

```bash
cargo build --no-default-features --features sdl2-bundled
```

## Rotação e entrada: o que mudou em 13/12/2026

Duas regras da imagem nova chegaram a este jogo:

1. **O toolkit gira; o jogo não.** Desde a imagem `1263fc6` o `libSDL2` apresenta
   o quadro girado sozinho (painel 720×1280 entregue como janela 1280×720). O
   aviso da engine que dizia `the picture will be turned` virou mentira e passou
   a olhar o **modo entregue** — só avisa quando ninguém girou de fato. Medido no
   X55:

   ```text
   antes   WARN  the panel reports rotation 90° counter-clockwise (fbcon=Some(3)); ...
                 so the picture will be turned
   depois  INFO  the panel reports rotation 90° counter-clockwise; the toolkit
                 rotated the present and delivers a landscape mode, so the engine draws upright
   ```

   É **adição local deste vendor** (`vendor/giochi-engine/src/platform/sdl.rs` e
   o comentário do `rotation.rs`), declarada para não se perder na próxima
   sincronização — a proposta foi para o GIOCHI-ENGINE-3D.

2. **Uma fonte de entrada: o `Giochi Gamepad`.** Este jogo passou a abrir **só** o nó do contrato quando ele existe (`input_evdev::escolher_fonte`, com teste). Antes abria todos os `event*`; a duplicata era inofensiva porque o estado é `código → nível` (escrever o mesmo valor na mesma chave é idempotente), mas a regra é uma fonte só — e é ela que segura o defeito no dia em que os mapas divergirem. Medido no X55: `controle: fonte é o contrato (Giochi Gamepad)`.

## Estrutura

```text
src/
├── main.rs              host: SDL2 + EGL + laço de passo fixo
├── lib.rs               o jogo como biblioteca (testável sem janela)
├── state.rs             score, vidas, wave, pausa
├── diag.rs              argumentos de linha de comando e BMP
├── bench.rs             medição de intervalo e de trabalho por quadro
├── gameplay/
│   ├── arena.rs         asteroide + céu + luzes
│   ├── camera.rs        câmera orbital (yaw/pitch/distância)
│   ├── collision.rs     esfera × AABB e raio × AABB
│   ├── enemy.rs         o cubo hostil e a paleta
│   ├── enemy_pool.rs    pool fixo de 15
│   ├── partida.rs       simulação (spawn, dano, tiro) e o desenho dos cubos
│   └── weapon.rs        cadência, raio de tiro e escolha do alvo
├── audio.rs             cinco efeitos sintetizados + carga no mixer
├── gameplay/tremor.rs   tremor de câmera (translação determinística)
├── screens.rs           as telas (menu, jogo, fim) e as transições puras
├── gameplay/dificuldade.rs  intervalo, velocidade e cubos por onda
├── gameplay/piloto.rs   jogador automático com limites humanos (mede a dificuldade)
├── ui/
│   ├── mod.rs           câmera da HUD, matriz de pixel e batelada por cor
│   ├── font.rs          fonte 5x7 em dados (sem arquivo, sem licença)
│   ├── hud.rs           layout em pixels e os efeitos (+100, dano, aviso)
│   └── reticle.rs       a mira: geometria do ícone e estado do flash
├── utils/
│   ├── math.rs          clamp, lerp, ângulos
│   ├── procedural_mesh.rs  icosphere distorcida, cubo, campo de estrelas
│   └── rng.rs           sorteio determinístico (céu e posições de spawn)
└── benches/frame_time.rs  custo de simulação por quadro, sem GL
vendor/                  snapshot da engine (NÃO editar)
```

## Por que o som é sintetizado

Mesma razão das malhas procedurais: um `.wav` é um binário no pacote, com licença
para discutir e mais um caminho para faltar na imagem. `src/audio.rs` gera os
cinco efeitos (senoides, quadradas e ruído determinístico) e os carrega por
`Chunk::from_raw_buffer` — sem decodificador, sem arquivo.

`Mix_QuickLoad_RAW` exige as amostras **no formato que o mixer abriu**
(`AUDIO_S16LSB`, estéreo, 44 100 Hz), e não converte nada: por isso o formato é
contrato e tem teste.

`AudioSystem::load_sound` da engine só aceita caminho de arquivo. Falar com o
`sdl2::mixer` direto funciona porque a engine **leaka** o `Sdl2MixerContext` de
propósito, mantendo o dispositivo aberto. **Vale reportar à equipe da engine:**
falta um `load_sound_from_bytes`. O `Cargo.toml` já depende do `sdl2` direto pelo
mesmo motivo no mouse relativo.

## Por que o tremor é translação e não giro

A primeira versão gemia `yaw`/`pitch`, e a medição derrubou: a câmera orbita o
alvo, então girar em volta dele mantém o asteroide **centrado** e o quadro quase
não muda — **1,14 px** de deslocamento em 720p.

Transladar o olho **e** o alvo juntos desloca o quadro inteiro sem girar: a
direção de visão não muda e o efeito mede **10,3 px**. A amplitude é em unidades
de mundo, e um teste a converte para pixel nos dois painéis para o número não
voltar a ser arbitrário.

## Por que a HUD não usa `SDL2_ttf`

O plano pedia o `SDL2_ttf` da engine, e ele existe nas duas imagens. Mesmo assim a
fonte é uma tabela de 5×7 bits em código:

- o `ttf::init` do SDL **não pode ser chamado duas vezes** — o launcher já pagou
  caro por isso ao voltar de um jogo;
- fonte em arquivo é mais um item no pacote, com licença para discutir;
- desenhar texto pelo caminho 2D do SDL exigiria um segundo renderer na mesma
  janela, e o ADR-037 fixa um renderer por jogo.

Cada célula acesa vira uma instância do quad unitário, então o texto inteiro sai
em uma chamada por cor. O preço é não ter acento nem minúscula — a HUD é toda em
caixa alta.

## Por que não há `Engine` no `main.rs`

`giochi_engine::Engine` é a fachada **2D**: ela cria um `RenderContext` sobre
`sdl2::render`. O ADR-037 da engine fixa que um jogo escolhe um renderer e não
troca em tempo de execução — este jogo é 3D, e as duas coisas não compartilham
janela.

O que se reusa é o resto: `Platform`, `Window` (com a flag OpenGL), `Input`,
`AudioSystem`, `GameLoop` e `FrameClock`. O laço em `main.rs` tem o mesmo desenho
do `Engine::run`: passo fixo de 1/60 s, acumulador com teto, um `render` por
quadro de tela.

## ARM64 (handheld)

```bash
bash ../../../scripts/compilar-jogo-arm64.sh --jogo giochi-defender
```

O script usa o sysroot do próprio aparelho e o wrapper de `rust-lld` do
`compilar-launcher-arm64.sh`. `Cross.toml` cobre o caminho reprodutível em CI.

Validado no **X35H** em 09/11/2026: GLES 2 sobre Mali-G52 r1, 640×480,
49,3 fps com 15 cubos, sha256 do binário conferido nas duas pontas. Pendente no
R35S, cuja imagem é outra (bloco 3c).

## Testes

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo doc --no-deps
```

330 testes. A geometria, a câmera, a colisão, a simulação, a arma, a mira, o
layout da HUD, a síntese de som, o tremor, as **transições de tela** e a
**dificuldade por onda** são
testados sem abrir janela, e a captura headless (`--quadro`) é o que prova o
desenho.

`--teclas` empurra eventos na fila do **SDL**, então uma tecla percorre o caminho
de produção inteiro (fila → `poll_events` → `Input` → `key_pressed`). Foi ele que
pegou o `A` não mapeado no menu e a transição de fim que só acontecia com input.

Dois testes merecem nome, porque cada um pega um defeito que já aconteceu:
`um_retangulo_de_pixels_ocupa_os_mesmos_pixels` (a escala errada por um fator 2
fazia os marcadores saírem com metade do tamanho) e
`os_tres_blocos_do_topo_nao_se_sobrepoem` (vidas, onda e pontos crescendo até se
cruzarem num painel estreito — o `neon-drift` já pagou por esse).


## Licença

Proprietário — ver `metadata.json` quando o app for registrado em `apps.json`.
