# Cobrinha 3D

Jogo para os consoles Giochi, renderizado pela **GIOCHI-ENGINE 3D** com SDL2 e
OpenGL ES. O tabuleiro, as paredes, a cobra e a fruta são geometria 3D. O HUD,
as partículas, as texturas e o hot reload vêm da engine 0.5.

> **Alvo: handheld — não é um jogo de PC** (regra **R4** do
> [`AGENTS.md`](../AGENTS.md#41-r4--alvo-handheld-não-pc)). O binário versionado é
> `aarch64` com KMSDRM e joga-se no controle, na mão; o `x86_64` é **bancada** de
> medição e de teste sem ecrã — serve para `cargo test` e para o quadro
> offscreen, nunca para entregar.

A cópia da engine usada pelo jogo fica em [`vendor/`](./vendor/), isolada do
repositório compartilhado `GIOCHI-ENGINE-3D`. O snapshot agora corresponde à
**0.5.4** (tag `v0.5.4`, commit `9eddac0`) — a última release estável, sincronizada
em 03/12/2026. Inclui tudo o que a 0.5.0 trazia (fases 19–24) mais o Production
Pack da 0.5.3: glTF, materiais PBR-lite, câmeras de jogo, `save`, `i18n`, buses de
áudio e — o que este jogo passou a ter de graça — **frustum culling**. Atualizações
da equipe da engine não alteram esta cópia automaticamente.

A sincronização exigiu **uma** mudança no jogo: o `egui` do `crates/ui-sdl` subiu
de 0.32.3 para **0.33.3**, a versão que a engine vendoriza. Com duas versões no
grafo, o `HUD` não compilava (`expected ecolor::Color32, found Color32` — tipos de
mesmo nome e crates diferentes).

**Esta cópia tem uma alteração local, declarada para não se perder numa
resincronização:** `render3d/upscale.rs` e `render3d/renderer.rs` foram
estendidos para permitir **supersampling** (`MAX_SCALE` 1,0 → 2,0, com
`UNITY_SCALE` como identidade) — e a 0.5.4 **continua** a recusar escala acima de
1,0, então a alteração foi reaplicada de novo (declarada nos três lugares). O motivo e as medidas estão em
[Resolução](#resolução-800600-de-alvo-num-painel-de-640480). A 0.5.0 já traz o
outro lado do passe de upscale — a reposição do `glDepthMask` — que a 0.2.2 não
tinha e que era o **bug gráfico** descrito abaixo.

O desenho tem limite rígido configurável de **1 a 75 FPS** (padrão: 75); o
núcleo também limita o ritmo a 75. A simulação usa passo fixo, independente da
frequência de desenho. O jogo solicita GLES 3.0 por padrão e tenta GLES 2.0 se
não conseguir criar o contexto. GLES 2.0 é o requisito mínimo declarado para os
aparelhos Giochi.

## O bug gráfico corrigido

A 0.2.2 vendorizada desligava o `glDepthMask` no passe de upscale e **nunca o
religava**. O `glClear(GL_DEPTH_BUFFER_BIT)` do quadro seguinte era mascarado, o
depth buffer guardava a geometria do quadro anterior e, a partir do **segundo**
quadro, objetos mais distantes deixavam de aparecer — a cena parecia se
auto-ocultar. O primeiro quadro saía perfeito, então uma captura `--quadro`
isolada não pegava o defeito; era preciso jogar.

A 0.5.0 repõe o mask depois do blit (`upscale.rs`) e o `GlState::apply` o liga
em todo início de quadro (`context/state.rs`), que é a segunda rede de
segurança. O jogo mantém o supersampling **e** ganhou um teste de regressão:

```bash
cargo test -p giochi-cobrinha --test upscale_segundo_quadro
```

O teste desenha dois quadros a 1,25 (o padrão do jogo, não um valor de teste) e
exige que o cubo mais distante do segundo quadro apareça. Contra a 0.2.2 ele
falha com "o segundo quadro escalado está vazio"; contra a 0.5.0 passa.

## A rotação passou a ser do toolkit (imagem de 06/12/2026)

O `GIOCHI-SYSTEM` fechou a rotação do X55 **no toolkit**: o `libSDL2` da imagem
`1263fc6` (patch `b4f2244`) lê a propriedade DRM `panel orientation` e apresenta
o quadro girado, entregando ao app uma janela **1280×720** num painel 720×1280.

O jogo decidia a rotação **antes** de olhar a janela (`GIOCHI_ROTATE` →
arquivo → `fbcon/rotate`), então girava de novo: 180° fora. A guarda
[`video::aplicar_guarda`](crates/ui-sdl/src/video.rs) resolve pelo único sinal
que vale em qualquer imagem — o formato da **janela**:

```text
antes   cobrinha: painel 1280x720, ... rotação Ccw90 (sistema (fbcon/rotate)), projeto 720x1280
depois  cobrinha: painel 1280x720, projeto 1280x720, rotação Nenhuma (janela paisagem (o toolkit girou))
```

Numa imagem sem o patch a janela é o painel (retrato) e a guarda não age: o
mesmo binário gira como antes. Cinco testes cobrem os casos
(`janela_paisagem_zera_o_giro_declarado`, `janela_retrato_mantem_o_giro_declarado`,
`a_guarda_nao_inventa_giro`, `o_resolver_recusa_girar_janela_paisagem`,
`a_origem_da_decisao_so_muda_quando_a_guarda_agiu`), e os dois primeiros foram
provados a falhar com a guarda desligada.

O mesmo arquivo vendorizado (`vendor/giochi-engine/src/platform/sdl.rs`) deixou
de imprimir o aviso `the picture will be turned` quando é o toolkit que gira —
**adição local deste vendor**, declarada como as outras. Neste jogo o aviso
nunca chegou a aparecer: sem `logger` instalado e com `lto = true`, todas as
chamadas de `log` são dobradas fora do binário (`grep -a 'video driver'
bin/giochi-cobrinha` = 0 ocorrências; no `giochi-tower`, que instala
`env_logger`, = 2). Quem imprime é o `tower` e o `defender`, e é neles que a
mudança se mede — `WARN` → `INFO` no X55.

## O que a engine 0.5 trouxe para o jogo

| Novidade da engine | Onde o Cobrinha usa |
| --- | --- |
| HUD `GlesHud` (egui sobre GLES 2.0) | `hud.rs` — pontos, recorde, estado e diagnóstico F1 |
| Partículas 3D (`BillboardParticleSystem`) | `efeitos.rs` — estouro da fruta comida, explosão da morte e brilho da fruta |
| Texturas (`create_texture_from_rgba` + `draw_mesh_textured`) | `recursos.rs` desenha a casca/cabo/folha da maçã em 128×128, sem PNG no pacote |
| Malha OBJ (`load_obj_mesh`) | `assets/modelos/maca.obj` — maçã low-poly gerada por `scripts/gerar-modelos.mjs` |
| Hot reload (`FileWatcher` + `ShaderReloader`) | `recarga.rs` — recarrega `assets/shaders/fruta.*` e o OBJ no mesmo handle |
| Profiler (`FrameCounters`) | HUD detalhado (F1) e campos `draws`/`vertices` no `--json` |
| Static batching e instancing | tabuleiro, paredes, corpo da cobra e dígitos do placar 3D |
| Upscaling | supersampling 1,25 (800×600 num painel 640×480), agora com depth correto |

Não são usados, e o motivo é o desenho do jogo — não falta de integração:

- **Física (Rapier 2D/3D)**: a cobrinha é de grade e passo discreto; um mundo
  físico não muda a regra e custaria ~2 MB no binário.
- **Rede (`giochi-net`)**: o jogo é de um jogador só.
- **C ABI**: o jogo é Rust nativo; a ABI serve a consumidores C.
- **UI 2D/animação de sprites**: o caminho 3D não usa `sdl2::render`
  (ADR-037); o HUD egui cobre o que a UI 2D faria.

## Resolução: 800×600 de alvo num painel de 640×480

O jogo **supersampleia** por padrão: o quadro é desenhado em **800×600** e
apresentado em 640×480. Foi pedido do dono do projeto — *"é um jogo leve, acho
que por ele em 800×600 daria para manter acima dos 60 fps ou 45 pelo menos"* —
e o número caiu exatamente no fator 1,25 (640 × 1,25 = 800).

```bash
giochi-cobrinha                 # padrão: alvo 800x600, apresenta no painel
giochi-cobrinha --escala 1      # desenha na resolução da tela
giochi-cobrinha --escala 2      # 1280x960 de alvo (4x o custo de fill)
```

`--escala` aceita **0,25 a 2,0**; abaixo de 1 reduz (mais FPS), acima
supersampleia (mais nitidez). O padrão é `1.25`.

### O que mudou na engine vendorizada

`Upscaler` só sabia **reduzir**: `MAX_SCALE` era `1.0` e `set_render_scale`
filtrava por `< MAX_SCALE`. Agora são `2.0`, existe `UNITY_SCALE = 1.0` como "sem
escala" (o filtro passou a ser `!= 1.0`) e `sanitise_scale` devolve **1,0** para
valor inválido — antes devolvia `MAX_SCALE`, que com o teto novo significaria
supersampling dobrado a partir de um `NaN`.

O caminho de desenho é o **mesmo** nos dois sentidos: alvo `800x600` → passe
final com filtro linear → `640x480`. Não há um segundo caminho de desenho para
envelhecer diferente.

### Medições anteriores (snapshot 0.2.2)

> As medições abaixo foram feitas antes da 0.5.0, sem HUD egui e sem
> partículas. O caminho de render é o mesmo, mas o custo do HUD (atlas de fonte
> e alguns draw calls) não está incluído. Meça de novo no aparelho com
> `--fps-teto 75 --quadros 600 --json`: o campo `draws` diz quantas draw calls
> o quadro custou.

```text
--escala 1.0   49,3 fps    521 cores distintas no quadro
--escala 1.25  49,2 fps  4 604 cores distintas no quadro
```

**Custo: nenhum mensurável** (−0,2 %, dentro do ruído), e o ganho é real: os
dois quadros diferem em **13,41 %** dos pixels, e as cores distintas vão de 521
para 4 604 — é a antialiasing das bordas, que antes eram degrau puro.

No PC, com HUD, partículas e textura (build debug, 640×480 apresentado a partir
de 800×600), o laço fica em **~74 FPS** com teto de 75; o número de referência
do aparelho precisa ser medido de novo.

### `--quadro` lia o alvo intermediário

Com escala de render o `drawable_size()` do renderer é o **alvo** (800×600), e
`--quadro` gravava um BMP de 800×600 chamando `read_pixels` de uma janela de
640×480 — região fora da tela. A captura usa o tamanho da **janela**: o BMP sai
sempre do tamanho do que é apresentado. `--quadro` com `--quadros N` captura o
**último** dos N quadros, que é o que permite ver o depth corrigido e as
partículas.

## Construir e testar

```bash
# Na raiz do repositório
bash scripts/compilar-jogo-arm64.sh --jogo cobrinha

# Testes do jogo (72 no total)
cd app/jogos/cobrinha
cargo test --workspace
cargo clippy --workspace --all-targets

# Build sem egui/hot reload: placar 3D de cubos, binário menor
cargo build -p giochi-cobrinha --no-default-features

# Testes do snapshot da engine (GLES/offscreen)
cd vendor
SDL_VIDEODRIVER=offscreen cargo test -p giochi-engine-3d \
  --no-default-features --features hud,sdl2-system \
  --test upscale --test instancing --test static_batch --test mesh_pipeline \
  --test lighting --test context_smoke --test textures_3d --test obj_models \
  --test hud_render
```

O script de cross-compile resolve o SDL2 do aparelho. Não compile nem altere
arquivos no repositório separado da engine; a dependência local está em
`vendor/`. O `vendor/assets/` é o mínimo que os testes da engine leem
(`checker.png`); os assets do jogo ficam em `assets/`.

No aarch64, o release com HUD/egui/hot reload mede **2,9 MB** e continua a
precisar só de `libSDL2` (verificado com `readelf -d`). Com
`--no-default-features` — placar 3D de cubos, sem egui e sem `notify` — mede
**0,64 MB**. O custo do HUD é quase todo o atlas de fontes do egui; num pacote
apertado, é a primeira coisa a cortar.

## Diagnóstico

```bash
giochi-cobrinha --versao
giochi-cobrinha --fps-teto 75 --quadros 150 --json
giochi-cobrinha --escala 1.25 --quadro /tmp/cobrinha.bmp   # alvo 800x600
giochi-cobrinha --quadros 240 --quadro /tmp/fim.bmp        # último quadro
giochi-cobrinha --tamanho 640x480 --quadro /tmp/cobrinha.bmp
giochi-cobrinha --tamanho 720x1280 --quadro /tmp/cobrinha-retrato.bmp
giochi-cobrinha --sem-hud --quadro /tmp/placar3d.bmp       # placar 3D
giochi-cobrinha --perfil --quadro /tmp/diag.bmp            # HUD detalhado
giochi-cobrinha --sem-textura --quadro /tmp/cru.bmp        # fruta em cor sólida
GIOCHI_GL_VERSION=2 giochi-cobrinha
GIOCHI_ROTATE=ccw giochi-cobrinha
GIOCHI_HOT_RELOAD=1 giochi-cobrinha                        # vigia em release
```

`--fps-teto` aceita apenas valores entre 1 e 75. `--quadros` termina após o
número solicitado; `--json` relata quadros, FPS médio observado, GLES ativo,
instancing, draw calls, vértices, partículas, HUD e escala. `--quadro` grava o
back buffer antes do swap. `--tamanho` simula a dimensão do painel e evita usar
a orientação do sistema de teste.

`GIOCHI_ASSETS` aponta a raiz de assets; sem ela a procura é pelo cwd, pelo
diretório do executável e por `bin/../assets`. Se o OBJ não carregar, o jogo
avisa e usa a esfera embutida; se o shader não compilar, usa o `textured`
embutido. O jogo não deixa de abrir por causa de um asset.

## Arquitetura

```text
crates/core
├── jogo.rs       regras, colisão, crescimento e RNG determinístico
├── relogio.rs    simulação em passo fixo e limite de 75 FPS
└── entrada.rs    códigos evdev → ações

crates/ui-sdl
├── main.rs       SDL, contexto GLES, laço limitado e CLI
├── cena3d.rs     tabuleiro em static batches, malha OBJ/texturizada e instancing
├── efeitos.rs    partículas 3D (comida, morte e brilho)
├── hud.rs        placar e diagnóstico em egui/GLES; sem a feature, placar 3D
├── recarga.rs    hot reload de shader e OBJ (opt-in em release)
├── recursos.rs   procura de assets e textura procedural da maçã
├── video.rs      orientação declarada pelo sistema
└── evdev.rs      leitura em thread separada e fila SPSC

assets/
├── modelos/maca.obj
└── shaders/fruta.vert|frag

scripts/gerar-modelos.mjs   gera o OBJ (node)

vendor
├── assets/                 checker/player usados pelos testes da engine
├── giochi-engine
└── giochi-engine-3d
```

O tabuleiro imutável é enviado em dois lotes estáticos; segmentos da cobra e
segmentos do placar usam instancing quando o contexto oferece suporte. Sem
instancing, o jogo desenha cada mesh individualmente. As regras e a entrada
evdev permanecem independentes da renderização.

O HUD é desenhado depois da cena e antes do `end_frame`, dentro do alvo de
render: com supersampling o texto também é reduzido no passe final. O primeiro
quadro roda o egui duas vezes porque o primeiro `run` monta o atlas de fontes;
sem isso o HUD piscaria ausente no arranque.

## Controles

| Entrada | Ação |
| --- | --- |
| direcional (544–547) | muda a direção |
| **A** (305, `BTN_EAST`) / START (315) | começa ou recomeça |
| **B** (304, `BTN_SOUTH`) / SELECT (314) | sai |
| setas, Espaço, Esc, Q | atalho **de bancada** (x86_64), não suporte a PC |
| F1 | abre/fecha o diagnóstico do HUD — também de bancada |

Os códigos vêm do `/etc/giochi/buttons.map`, não desta tabela: ela mostra o
canónico, que é o mesmo nos três aparelhos hoje. Um mapa diferente é respeitado
sem recompilar — ver "A e B estavam trocados", abaixo.

O jogo é jogado no controle: as linhas de teclado existem para desenvolver sem
o aparelho na mão, e uma ação que só exista em tecla é defeito (R4).

### A e B estavam trocados no aparelho, e por isso o jogo saía

Sintoma que chegou do R35S: **apertar A saía da partida, apertar B começava**.
Não era o controle — era o mapa do jogo.

O `/etc/giochi/buttons.map` do GIOCHI-SYSTEM declara, **nos três aparelhos**:

```text
a = BTN_EAST    # 305
b = BTN_SOUTH   # 304
```

O jogo assumia a convenção do SDL (`BTN_SOUTH` = A) e mapeava:

```rust
SOUTH | START => Acao::Confirmar,   // 304 — é o B no aparelho
EAST | SELECT => Acao::Sair,        // 305 — é o A no aparelho
```

Os dois botões ficaram trocados no hardware. No X55 o mapa é idêntico; o
`giochi-defender` nunca sofreu disso porque lê o mapa **por nome**
(`nivel("a")`, `nivel("b")`) em vez de fixar códigos.

**Correção:** o jogo lê o `buttons.map` e resolve `a`/`b`/`up`/`down`/… para
códigos. Um aparelho que declare outro layout continua jogável, e um aparelho
novo entra editando o mapa lá — sem tocar no jogo. Sem ficheiro legível fica o
canónico (`a = 305`, `b = 304`).

O arranque passou a dizer qual mapa está em vigor, porque sem isso "A sai do
jogo" não distingue mapa errado de mapa ausente:

```text
cobrinha: mapa de botões: /etc/giochi/buttons.map
```

### Uma fonte de entrada: o `Giochi Gamepad`

O sistema passou a publicar um controle virtual **`Giochi Gamepad`** (um nó, 17
botões de código fixo, 4 eixos em -32767..32767). Os nós físicos **continuam
existentes** — o virtual é um espelho deles, com os mesmos códigos.

Ler todos os `event*` entregava cada apertão **duas vezes**:

| Aparelho | nós físicos | o jogo abria |
| --- | --- | --- |
| X55 (RK3566) | `gpio-keys-control`, `adc-joystick`, `gpio-keys-vol`, `rk805 pwrkey`, jack | **6 dispositivos** |
| R35S (RK3326) | `r36s_Gamepad`, `gpio-keys-vol`, jack | **4 dispositivos** |

Agora abre **um só**: o do contrato. Se o daemon não estiver a correr (imagem
anterior, PC, CI), volta aos nós físicos — sem espelho não há duplicata. Os três
caminhos foram medidos no R35S:

```text
com o daemon       1 dispositivo (contrato: Giochi Gamepad)
daemon parado      3 dispositivos (nós físicos)
daemon de volta    1 dispositivo (contrato: Giochi Gamepad)
```

**A duplicata sozinha não era o defeito visível**: `Dir` repetido e `Confirmar`
repetido são idempotentes. O que quebrava o jogo era o mapa trocado, acima. As
duas correções ficam porque a duplicata é real e o contrato (issue #2) pede uma
fonte só.

O `--json` expõe `entrada` (quantos nós), `fonte` (`"Giochi Gamepad"` ou
`"fisico"`) e `mapa` (caminho lido ou `"canonico"`).

### Prova no hardware, sem dedo

Premir um botão físico remotamente não é possível, então a cadeia
`evento → Acao → jogo` foi medida com um injetor uinput que cria um nó chamado
`Giochi Gamepad` e aperta um código:

```text
injeta A (305) aos 5 s → fim — 700 quadros   (não saiu: A confirma)
injeta B (304) aos 5 s → fim — 193 quadros   (saiu: B sai)
```

Antes da correção, o mesmo injetor com `305` saía do jogo — era esse o defeito
que se sentia como "os botões estão trocados".

> **Pendência R4 (registrada, não corrigida):** o overlay de diagnóstico
> (`F1`, `crates/ui-sdl/src/main.rs:647`) **não tem botão equivalente**, então
> num handheld ele é inalcançável. É a mesma classe de defeito que a revisão de
> controles do `neon-drift` corrigiu lá. A correção óbvia é dar o overlay a um
> botão livre e manter o `F1` como atalho — mas isso muda o mapa documentado e
> pede verificação no aparelho, por isso está aqui antes de ser feita.

Até três mudanças de direção podem ficar enfileiradas para que viradas rápidas
sejam aplicadas em passos sucessivos, sem aceitar uma inversão de 180°.
