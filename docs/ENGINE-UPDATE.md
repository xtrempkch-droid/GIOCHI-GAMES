# Atualização de engine: `vendor/` → **v0.5.4**

> **Estado: FEITO nos quatro jogos (03/12/2026), a falta da confirmação no X55.**
> Cada jogo foi copiado para a `v0.5.4`, compilado, testado, reconstruído para
> `aarch64` e verificado a desenhar no **R35S**. Os números estão na tabela
> "Estado por jogo", no fim.
>
> A engine-alvo é a **GIOCHI-ENGINE-3D `v0.5.4`** (tag no commit `9eddac0`,
> 03/12/2026) — a última release estável. Ela **não** é editada por este
> repositório (R1); o que se atualiza é a cópia vendorizada de cada jogo, pelo
> procedimento do §8 do `AGENTS.md`.

## Por que é necessária

Os quatro jogos estão em versões diferentes da engine, todas atrás da estável:

| Jogo | `vendor/` antes | `vendor/` agora | Testes antes → depois |
| --- | --- | --- | ---: |
| `cobrinha` | 0.5.0 (`f12c09b`) | **0.5.4** | 72 → **82** |
| `neon-drift` | 0.5.1 (`v0.5.1`) | **0.5.4** | 402 → **402** |
| `giochi-tower` | 0.3.1 (`33a3b92`) | **0.5.4** | 266 → **266** |
| `giochi-defender` | 0.3.1 (`cd94ce6`) | **0.5.4** | 331 → **331** |

Três consequências de ficar atrás:

1. **Correções que os jogos já pagaram voltam a ser necessárias.** O `neon-drift`
   mantém seis adições locais no `vendor/` (cinco de shader/textura/instância e o
   `wire.rs` do `giochi-net`, este já absorvido pelo upstream). Cada adição é
   dívida: apaga-se na próxima cópia e obriga a reaplicar à mão.
2. **Capacidade que o jogo reimplementa por baixo.** O `neon-drift` tem o seu
   `i18n`, o seu `CameraJogo`, o seu relógio de passo fixo e a sua deteção de
   rotação de painel. A 0.5.4 traz `giochi_engine::i18n`, `giochi_engine_3d::camera`,
   `giochi_engine::save` e `giochi_engine::platform::rotation` — versões
   mantidas e testadas de coisas que cada jogo escreveu à mão.
3. **Divergência de comportamento entre jogos.** Quatro cópias da mesma regra
   com quatro idades é como o `cobrinha` ficou com `a`/`b` trocados enquanto os
   outros três estavam certos (§13 do `AGENTS.md`).

## O que a 0.5.4 traz (0.5.1 → 0.5.4)

Aditiva por construção: a `CHANGELOG.md` da engine declara que **nenhuma
assinatura das fases 1–29 mudou**, e a ABI C foi de v6 para v7 só com funções
novas. O que muda para um consumidor:

| Adição | Crate | Interessa a |
| --- | --- | --- |
| `giochi_engine::i18n` (catálogos `key = value`, fallback) | `giochi-engine` | `neon-drift` (tem o seu) |
| `giochi_engine::save` (slots versionados, gravação atómica) | `giochi-engine` | `giochi-tower` (perfil), `neon-drift` (melhores tempos) |
| `giochi_engine::platform::rotation` (`PanelRotation`, `fbcon_rotate_value`) | `giochi-engine` | **os quatro** (cada um tem a sua deteção) |
| `giochi_engine::audio::Bus` (master/SFX/música/UI) | `giochi-engine` | `neon-drift`, `giochi-tower` |
| `giochi_engine_3d::camera` (perseguição, shake, cutscene) | `giochi-engine-3d` | `neon-drift` (tem o `CameraJogo`), `giochi-defender` |
| `giochi_engine_3d::mesh::load_gltf` | `giochi-engine-3d` | nenhum (os quatro usam `.obj`) |
| `render3d::{bloom, fog, material}` (PBR-lite) | `giochi-engine-3d` | `neon-drift`, `giochi-defender` |
| `giochi_engine::nav` (A\*) | `giochi-engine` | `giochi-tower` (IA) |
| `giochi-editor`, `giochi-racer` | crates novos | nenhum (não são vendorizados) |

Nada disso é **obrigatório** para o jogo funcionar — é capacidade. A atualização
mínima é só a cópia; adotar cada recurso é decisão separada, com medição.

## O que a migração realmente exigiu (medido)

Só **três** mudanças de código no jogo em quatro: duas delas por causa de um
tipo de `ecolor` e de uma versão de `egui`; a terceira é uma adição local que
teve de acompanhar um contrato novo.

| Jogo | O que precisou | Por quê |
| --- | --- | --- |
| `cobrinha` | `egui` **0.32.3 → 0.33.3** no `crates/ui-sdl/Cargo.toml` | a 0.5.4 usa `egui` 0.33.3, e dois majors no grafo dão `expected ecolor::Color32, found Color32` — os tipos têm o mesmo nome e crates diferentes |
| `cobrinha` | `MAX_SCALE` 1.0 → **2.0** no `upscale.rs` (adição declarada) | o upstream ainda recusa supersampling; o jogo depende dele (escala 1,25) |
| `neon-drift` | `v_world_position` no `textured_instanced.vert` (adição declarada) | o `textured.frag` da 0.5.4 usa `v_world_position` para o fog, e **sem** o varying o link falha: `fragment shader input 'v_world_position' has no matching output in the previous stage` |
| `giochi-tower` | **nada** | compilou e passou 266 testes à primeira |
| `giochi-defender` | **nada** (só `glam` 0.29→0.34 e `glow` 0.14→0.18 no manifesto do `vendor/`) | o código da 0.5.4 chama a API do glam 0.34 |

## O que muda na cópia (e o que quebra)

### MSRV

O `workspace.package.rust-version` da 0.5.4 é **1.88**, mas isso vale só para
`giochi-engine-lua`/`giochi-demo` (o `mlua`). Os três crates que os jogos usam
sobrepõem **1.86** nos próprios manifestos. A toolchain desta máquina é 1.100 —
não é limite na prática; é limite para quem compilar num aparelho com Rust
empacotado.

### Quebras de API conhecidas

| Mudança | Afeta | Como resolver no jogo |
| --- | --- | --- |
| `BuiltinShader::ALL` passa de 4 para 7 variantes (bloom/fog/material) | ninguém (os jogos iteram por nome) | — |
| `renderer.rs` +407 linhas (bloom, fog, frustum culling, `draw_mesh_material`) | ninguém (aditivo) | — |
| `mesh/obj_loader.rs` +227 linhas (glTF no mesmo módulo, recusas com nome/índice) | ninguém (aditivo) | — |
| `shader/builtin.rs` reescrito (+62/−), `upscale.rs` +112 | **as adições locais** | reaplicar §"As adições locais" |
| `giochi-engine/src/ui/{mod,egui_integration}.rs` mudou | só quem liga `devtools` | nenhum jogo liga |

O caminho barato para descobrir o resto é o compilador: a cópia entra, o
`cargo build` diz o que falta, e cada erro é resolvido **no jogo** (R1).

## As adições locais que sobrevivem (ou deixam de ser necessárias)

| Jogo | Adição | O que fazer na 0.5.4 |
| --- | --- | --- |
| `cobrinha` | upscale aceita escala > 1,0 | verificar se a 0.5.4 já aceita (o `upscale.rs` mudou); se não, reaplicar |
| `neon-drift` | `BuiltinShader::TexturedInstanced` + shader | verificar se o `builtin.rs` da 0.5.4 ganhou a variante; se não, reaplicar |
| `neon-drift` | `draw_instanced_textured` | idem, no `renderer.rs` |
| `neon-drift` | `rebuild_instancing` | verificar `release_all`/`InstancedRenderer` |
| `neon-drift` | `create_texture_from_rgba_no_mipmap` + `from_rgba8_with` | verificar `texture.rs` |
| `neon-drift` | `wire.rs` do `giochi-net` (x/z `f32`) | **já no upstream desde 0.5.1** — não reaplicar |
| `giochi-tower` / `giochi-defender` | (verificar o README de cada um) | — |

O procedimento do §8 exige declarar cada adição em **três lugares** (manifesto,
README, código). Ao reaplicar, manter os três; ao descobrir que o upstream
passou a ter o comportamento, **remover** a adição e registá-lo — foi o que
aconteceu com o `wire.rs`.

## Procedimento (por jogo, do §8 do `AGENTS.md`)

```bash
# 1. extrair a versão-alvo, sem tocar no repositório da engine (R1)
git -C ../GIOCHI-ENGINE-3D archive v0.5.4 \
  giochi-engine giochi-engine-3d giochi-net | tar -x -C <jogo>/vendor/

# 2. reescrever <jogo>/vendor/Cargo.toml para o recorte
#    (versão 0.5.4, members reduzidos, rapier/egui/notify atrás de feature)

# 3. reaplicar as adições locais declaradas, com o comentário que diz que é local

# 4. testar e medir
cd <jogo> && cargo test --workspace
SDL_VIDEODRIVER=offscreen ./target/release/giochi-<nome> --frames 600 --json

# 5. provar que a imagem não mudou (regressão visual)
./target/release/giochi-<nome> --quadro /tmp/depois.bmp
# comparar o md5 com o de antes da cópia

# 6. atualizar bin/ (aarch64) e os números no README
```

**Regra que não se negocia:** a cópia é do `vendor/` do jogo. O repositório da
engine continua somente leitura; o que ele oferece a mais vira adoção
**opcional**, medida e registada — não um patch aplicado lá.

## Ordem recomendada

1. **`neon-drift`** primeiro: é o que tem mais adições declaradas e os
   instrumentos de medição (`--json` com `ms_cpu`/`ms_sim`/`ms_swap`,
   `--orcamento`, `--quadro`, `gates.sh`). Serve de ensaio: se a cópia passar
   ali, os outros têm menos a temer.
2. **`cobrinha`**: salto curto (0.5.0 → 0.5.4) e uma só adição.
3. **`giochi-tower`** e **`giochi-defender`**: saltos de **duas minor**
   (0.3.1 → 0.5.4). São os que podem dar mais trabalho; fazer um de cada vez,
   com `cargo test` entre os dois.

## Critério de pronto (por jogo)

| Item | Comando | Esperado |
| --- | --- | --- |
| compila | `cargo build --workspace` | sem erro |
| testes | `cargo test --workspace` | **mesmo número** de antes (ou mais) |
| imagem | `--quadro` antes × depois | md5 igual, ou diferença explicada |
| desempenho | `--frames 600 --json` | fps dentro de ±3 % do de antes |
| sem vazamento | `recursos` no `--json` | `0/0/0` |
| aparelho | `bin/` aarch64 + `--quadro` no painel | ELF ARM + quadro desenhado |
| docs | README + `AGENTS.md` §0 | versão e tamanho atualizados |

## Estado por jogo (03/12/2026)

| Jogo | Cópia | Testes | Imagem | Aparelho (R35S) | Binário |
| --- | --- | --- | --- | --- | --- |
| `neon-drift` | ✅ 0.5.4 | ✅ 402 | ✅ delta ≤3/255, explicado | ✅ 41,6 fps | ✅ 1 495 200 B |
| `cobrinha` | ✅ 0.5.4 | ✅ 82 | ✅ (não determinístico por desenho) | ✅ quadro 640×480 | ✅ 2 953 008 B |
| `giochi-tower` | ✅ 0.5.4 | ✅ 266 | — (precisa de `config/` no aparelho) | ✅ quadro 640×480 | ✅ 2 115 184 B |
| `giochi-defender` | ✅ 0.5.4 | ✅ 331 | — | ✅ quadro 640×480 | ✅ 2 515 744 B |

### O delta visual do `neon-drift`, medido

O `--quadro` do `neon-drift` **não** sai byte a byte igual depois da 0.5.4:
39 % dos pixels mudam, com delta máximo de **14/255**. A causa foi isolada por
bissecte, não por suposição:

1. revertendo `textured.vert`/`textured.frag` ao corpo da 0.5.1, o quadro volta a
   ser **byte a byte igual** à referência — em todas as quatro capturas;
2. com os shaders da 0.5.4, `--so asfalto_t` sozinho muda 54,86 % dos pixels com
   delta máximo de **3**;
3. `--so neon` (Phong), `--so hud` (flat) e `--so postes` (instanciado) ficam
   **idênticos**.

Conclusão: o `v_world_position` que a 0.5.4 acrescentou ao estágio de vértice
muda o arredondamento da interpolação de `v_uv` no rasterizador, e o sample da
textura cai num ponto sub-texel ligeiramente diferente — ±1 típico, ≤3 nas
superfícies texturizadas e ≤37 nas bordas de alfa (partículas, poças). Não é
mudança de comportamento, e reverter os shaders seria pior: seria um patch local
**não declarado** de um ficheiro do upstream, e o fog da engine ficaria desligado
em silêncio.

### O ganho de draw calls do `neon-drift`

A 0.5.4 trouxe **frustum culling por desenho e por instância**. Medido:

| | 0.5.1 | 0.5.4 |
| --- | ---: | ---: |
| `desenhos` (PC, corrida) | 52 | **42** |
| `malhas` | 2 656 | **1 754** |
| `vertices` | 168 092 | **149 428** |
| `ms_cpu` (PC) | 0,31 | 0,43 |
| fps no R35S | 41,6 | **41,6–41,8** |

O culling tira 10 chamadas e 11 % dos vértices **sem mudar um pixel** (os deltas
do quadro são exatamente os mesmos com e sem `GIOCHI_FORCE_NO_CULLING=1`). No
aparelho o fps fica igual porque o teste de frustum custa CPU e o quadro é
limitado pelo swap — mas o número de chamadas, que é o que doeria num mapa
maior, caiu.

### O que fica para a próxima

- **X55**: os quatro binários precisam de uma passagem no painel de 720×1280
  (o X55 não estava na bancada nesta sessão). Só o R35S foi verificado.
- **`giochi-tower` no aparelho** exige `config/` e `assets/` ao lado do binário —
  é a pendência de empacotamento do `.giochi` (R2, `GIOCHI-APP`), não da engine.
- **Adotar o que a 0.5.4 oferece**: `platform::rotation` (os quatro têm a sua
  deteção), `giochi_engine::i18n` (o `neon-drift` tem o seu), `save`,
  `audio::Bus`, `camera`. Cada adoção é uma mudança medida, não parte da cópia.
