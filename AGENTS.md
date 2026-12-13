# AGENTS.md — Giochi Games

> Handoff técnico e **regras** deste repositório. Leia antes de continuar.
> Criado em 15/11/2026.
>
> **Quatro regras, e elas vêm antes de qualquer tarefa:**
> **R1** repositório alheio é **somente leitura** ([§2](#2-r1--repositório-alheio-é-somente-leitura)) ·
> **R2** **qualquer alteração** fora daqui vira **issue** ([§3](#3-r2--qualquer-alteração-fora-daqui-vira-issue)) ·
> **R3** o foco é a `GIOCHI-ENGINE-3D`, outras plataformas em segundo plano ([§4](#4-r3--o-foco-é-a-giochi-engine-3d-outras-plataformas-em-segundo-plano)) ·
> **R4** o alvo é **handheld**; o PC **não** é plataforma de entrega ([§4.1](#41-r4--alvo-handheld-não-pc))
>
> Lê-se o que é dos outros. Escreve-se só aqui. Precisa de mudar algo lá fora?
> Issue, com reprodução — nunca o commit.
>
> **Estes jogos não são para PC.** São para handhelds — `aarch64`, KMSDRM, painel
> pequeno, controle na mão. `x86_64` é a bancada onde se mede e se testa; um
> binário de PC que funcione não é entrega, e um item não fecha por ele. A regra
> inteira, com o que é permitido e o que não é, está no [§4.1](#41-r4--alvo-handheld-não-pc).
>
> O código deste repositório cita `AGENTS.md §12`, `§23`, `§24`, `§25`, `§31`,
> `§32` — números do documento do `GIOCHI-APP` **antes** de ele ser compactado e
> renumerado. O [§5](#5-as-citações-agentsmd-nn-espalhadas-no-código) explica
> quais migraram e quais apontam hoje para outro assunto.

## 0. Estado em uma tela

| Jogo | Versão | Engine vendorizada | Testes (`cargo test`) | Binário aarch64 |
| --- | --- | --- | --- | --- |
| `cobrinha` | 1.1.0 | **0.5.4** (`v0.5.4`) | **87** | 2 954 192 B |
| `neon-drift` | 1.1.0 | **0.5.4** (`v0.5.4`) | **407** | 1 495 608 B |
| `giochi-tower` | 0.1.0 | **0.5.4** (`v0.5.4`) | **266** | 2 116 688 B |
| `giochi-defender` | 0.2.0 | **0.5.4** (`v0.5.4`) | **333** | 1 837 832 B |

> **As quatro cópias vendorizadas estão na `v0.5.4`** (a última release estável,
> tag `9eddac0`), sincronizadas em 03/12/2026: testes iguais ou maiores em todos,
> binário `aarch64` reconstruído. O que a cópia exigiu, o delta visual medido do
> `neon-drift` (±3/255, explicado) e o que fica para a próxima estão em
> [`docs/ENGINE-UPDATE.md`](./docs/ENGINE-UPDATE.md).
>
> Os quatro **também foram verificados no X55** em 13/12/2026, na imagem
> `1263fc6` (a primeira cujo `libSDL2` gira sozinho): os quatro desenham em
> 1280×720 e nenhum gira o próprio conteúdo — ver [§4.2](#42-a-rotação-é-do-toolkit--o-jogo-não-gira-o-próprio-conteúdo).
> As contagens de teste incluem as guardas de rotação e o filtro de contrato de
> entrada (issues #7 e #2).

Todos os quatro são **Rust + SDL2 + GLES 2.0**, alvo `aarch64-unknown-linux-gnu`
(consoles Linux com KMSDRM). O `x86_64` é a **bancada de medição**, não um alvo —
ver [R4](#41-r4--alvo-handheld-não-pc). Cada jogo é um workspace Cargo próprio:
não há workspace na raiz e não deve haver — os jogos partilham a engine, não o
`Cargo.lock`.

---

## 1. Objetivo e fronteira

Todos os repositórios abaixo são **somente leitura**, sem exceção. A coluna
"como trato" diz o que fazer quando algo lá precisa de mudar.

| Repositório | Função | Como trato |
| --- | --- | --- |
| **Giochi Games** (este) | Os quatro jogos. É aqui que o trabalho acontece | **edito** |
| **GIOCHI-ENGINE-3D** | **A engine.** Fonte canónica de `giochi-engine`, `giochi-engine-3d`, `giochi-net` | leio; issue (R2) |
| GIOCHI-ENGINE | Engine anterior (0.1.0), fora do caminho dos jogos | leio; issue (R2) |
| GIOCHI-SYSTEM | Imagens Linux ARM64 por dispositivo (Buildroot) | leio; issue (R2) |
| GIOCHI-OS | Junção sistema + apps, imagem final por aparelho | leio; issue (R2) |
| GIOCHI-APP | Apps do sistema: launcher, forge, store, painel | leio; issue (R2) |
| `giochi-engine` | Clone separado da engine 0.1.0, em minúsculas | leio; issue (R2) |

Cada pasta é um **repositório Git individual**. A comunicação entre eles é sempre
por **artefacto declarado explicitamente** (ficheiro de release, catálogo,
`metadata.json`), nunca por caminho relativo presumido.

A engine chega aos jogos por **cópia vendorizada** (`vendor/` em cada jogo), que é
o que torna a regra R1 verificável: o jogo não tem como alcançar o repositório da
engine sem alguém copiar de propósito.

---

## 2. R1 — repositório alheio é **somente leitura**

**Todo repositório que não é este é somente leitura.** `GIOCHI-ENGINE-3D`,
`GIOCHI-ENGINE`, `giochi-engine` (minúsculas — é um clone separado, com o seu
próprio `HEAD`), `GIOCHI-SYSTEM`, `GIOCHI-OS`, `GIOCHI-APP` e qualquer outro:
lê-se, não se escreve. Nem para "corrigir rapidamente", nem para "experimentar e
reverter depois".

Precisou de uma alteração lá? **Abre-se uma issue** ([R2](#3-r2--qualquer-alteração-fora-daqui-vira-issue)) e a equipa dona trata. Não se implementa, não se
"deixa pronto no branch", não se manda patch aplicado.

Isto não é burocracia: o `vendor/` de cada jogo é uma cópia de um **commit
específico** da engine. Uma alteração no repositório da engine muda o HEAD de um
sítio que quatro jogos consomem por cópia, e o defeito aparece num jogo que
ninguém tocou semanas depois.

### Como se verifica (obrigatório antes de dizer "acabei")

```bash
# todos de uma vez, antes e depois da sessão
for r in GIOCHI-ENGINE-3D GIOCHI-ENGINE giochi-engine GIOCHI-SYSTEM GIOCHI-OS GIOCHI-APP; do
  printf '%-20s %s  %s\n' "$r" \
    "$(git -C ../$r rev-parse --short HEAD)" \
    "$(git -C ../$r status --porcelain | wc -l) sujo(s)"
done
```

A coluna dos ficheiros sujos tem de dar **o mesmo número** no fim, e o `HEAD` tem
de ser o mesmo. Se mudou, algo escreveu lá.

**O baseline não é zero, é o que se mediu no início.** Estes repositórios têm
trabalho em curso das equipas donas: medido em 15/11/2026, `GIOCHI-APP` estava
com 42 ficheiros modificados e `GIOCHI-ENGINE` com 7, nenhum deles meu. Comparar
contra zero daria alarme falso; comparar contra o início da sessão é o que
distingue "a equipa está a trabalhar" de "eu escrevi ali".

Corolário: se um comando deste repositório grava em `dist/` do repositório
alheio (o `aparelho.sh` grava capturas), confirme que a pasta está no
`.gitignore` de lá — `GIOCHI-APP/.gitignore` cobre `dist/`, e é por isso que uma
sessão de instalação não aparece como alteração.

### Eles mexem ao mesmo tempo

Estes repositórios **não estão parados à espera**: as equipas donas editam-nos
enquanto trabalhamos aqui. Medido em 15/11/2026, o `GIOCHI-APP/AGENTS.md` mudou
às 15:37 — durante a sessão que escrevia este documento.

Duas consequências que já custaram confusão:

- um `git status` que muda no meio da sessão pode ser **deles**, não nosso. Por
  isso o baseline é por ficheiro e por hora, não só uma contagem;
- nunca se conclui "o ficheiro diz X" a partir de uma leitura antiga. O
  `GIOCHI-ENGINE-3D` mudou de `f12c09b` para `622e8cc` **durante** esta mesma
  sessão, e um número citado antes já estava velho depois. Releia antes de agir,
  e cite o commit junto do número.

O precedente é o §25 do documento antigo, e está citado no
`giochi-tower/README.md`: *"NÃO EDITAR (regra R1)"*. A prática que funcionou foi
medir o `git status` **antes e depois** de cada sessão.

### O que R1 permite

| Permitido | Proibido |
| --- | --- |
| **Ler** o código da engine (é a documentação de referência) | Editar, criar ou apagar ficheiro em repositório alheio |
| `git log`/`git show`/`git diff` para consultar | `git commit`, `git push`, `git checkout --` lá |
| Copiar de novo para o `vendor/` de um jogo | "Corrigir só aqui para desbloquear" |
| **Abrir issue** com reprodução e proposta (R2) | Deixar alteração feita "para depois reverter" |
| Declarar um patch local **no jogo** (ver §8) | Deixar patch local sem declarar |

Escrever num repositório alheio inclui o que parece inofensivo: apagar um
temporário, `git clean`, corrigir um comentário, `cargo fmt`, gerar um
`Cargo.lock`. Se o comando pode mudar o `status` daquele repositório, não corre
lá — corre-se numa **cópia** (o `vendor/` deste repositório existe para isso) ou
não se corre.

### A exceção, e o preço dela

Um jogo pode precisar de um comportamento que a engine não tem. O `neon-drift`
tem cinco adições locais ao `vendor/` (shader com textura e instância, atlas sem
mipmap, etc.) e o `cobrinha` tem uma (upscale aceita escala > 1,0).

Repare que a exceção é **dentro deste repositório**: o patch vive no `vendor/` do
jogo, que é nosso. A engine continua intacta, e a issue aberta para ela é o que
faz o patch deixar de ser necessário um dia.

Quando não houver alternativa, o preço é **declarar nos três lugares**:

1. no `vendor/Cargo.toml` do jogo, em comentário;
2. no `README.md` do jogo, numa tabela "adições deste vendor" com o sintoma de
   cada uma quando ausente;
3. no próprio código da adição, num comentário que diga que é local.

Sem os três, a próxima sincronização do `vendor/` apaga a adição. Foi o que
obrigou a reaplicar à mão o patch de supersampling do `cobrinha` quando a cópia
subiu de 0.2.2 para 0.5.0 — a alteração estava declarada (foi por isso que se
soube o que repor), e mesmo assim o trabalho foi manual.

---

## 3. R2 — qualquer alteração fora daqui vira **issue**

Não é só defeito. **Qualquer** coisa que precise de ser mudada num repositório
que não este — bug, melhoria, texto errado, campo que falta no manifesto — vira
**issue** para a equipa dona. O repositório dela é somente leitura
([R1](#2-r1--repositório-alheio-é-somente-leitura)); a issue é o canal.

O relatório tem de conter, no mínimo:

| Campo | Conteúdo |
| --- | --- |
| **Sintoma** | o que se vê, em uma frase |
| **Reprodução** | comando exato, sem "passos vagos" |
| **Medido** | número antes × depois, ou o erro literal |
| **Causa raiz** | ficheiro e linha; se não se sabe, dizer que não se sabe |
| **Proposta** | diff ou descrição; opcional, mas encurta a conversa |
| **Impacto** | quantos jogos/consolas herdam aquilo |

E onde **não** se escreve:

| Não | Por quê |
| --- | --- |
| `GIOCHI-ENGINE-3D/src/…` | R1 — é somente leitura |
| mensagem de commit no repositório alheio | é o mesmo que editar, com passos extra |
| "corrigi provisoriamente no vendor e depois vejo" | o provisório fica |
| "apliquei o patch e avisei na issue" | a equipa dona decide; patch aplicado é alteração feita |

O trabalho **não fica bloqueado** por R2: o que o jogo precisa resolve-se **no
jogo** (com a exceção declarada do §2). O que R2 proíbe é a alteração ir parar ao
repositório de outra equipa sem passar pelo canal dela.

E uma issue aberta **fecha o item daqui**. Não se espera a correção do outro lado
para terminar a tarefa deste lado: registou-se o que falta, com reprodução, e a
tarefa local está entregue.

### Template (copiar)

````markdown
## Sintoma
<uma frase>

## Reprodução
```bash
<comando exato>
```

## Medido
antes:  <número / erro literal>
depois: <número / erro literal>

## Causa raiz
`<repo>/<ficheiro>:<linha>` — <o que a linha faz de errado>

## Impacto
- <jogo A>: <sintoma>
- <jogo B>: <sintoma>

## Proposta
<diff ou descrição>
````

---

## 4. R3 — o foco é a **GIOCHI-ENGINE-3D**; outras plataformas em segundo plano

Quando houver de escolher onde gastar esforço, a ordem é esta:

| Prioridade | O quê |
| --- | --- |
| 1 | **GIOCHI-ENGINE-3D** — a engine que os quatro jogos consomem |
| 2 | **os quatro jogos** deste repositório (defeito que o jogador vê) |
| 3 | **GIOCHI-SYSTEM / GIOCHI-OS** — a plataforma, quando o defeito é dela |
| 4 | GIOCHI-APP, GIOCHI-ENGINE (0.1.0), afinações de plataforma |

Consequências práticas:

- Uma decisão que sirva à engine vale mais do que a mesma decisão presa num
  jogo: se a correção é genérica, ela pertence à engine — e por R1 isso quer
  dizer **issue com proposta**, não commit.
- Não se abre trabalho de plataforma (imagem, kernel, launcher, otimização de
  sistema) enquanto houver um jogo a falhar no aparelho.
- Ports para outras plataformas (outros SoCs, outros sistemas, outras linguagens)
  ficam atrás das quatro linhas acima. A engine declara o alvo primário
  `aarch64-unknown-linux-gnu` com KMSDRM; `x86_64` é o ambiente de
  desenvolvimento, e serve para medir, não para entregar.
- "Funciona no PC" não fecha um item. O alvo é o aparelho, porque o que falha
  lá (KMSDRM, dono do DRM, `libpng` ausente, vblank de 60 Hz) não aparece
  no PC.

### 4.1 R4 — alvo handheld, não PC

**Os jogos deste repositório são para handhelds. Não são para PC, e não viram.**

A frase não é preferência de gosto: é o que decide o que conta como pronto, o
que entra num README e onde o esforço é gasto. Um jogo que só abre no PC não
está entregue; um que abre no aparelho está.

| O que o alvo é | Detalhe |
| --- | --- |
| **arquitetura** | `aarch64-unknown-linux-gnu` — o binário versionado em `bin/` é sempre ARM64 |
| **vídeo** | KMSDRM, `/dev/dri` **exclusivo**, sem X11 e sem Wayland |
| **entrada** | **controle na mão**, e só ele: sem teclado, sem mouse, sem tela de toque |
| **painel** | 3,5" a 5", frequentemente girado (retrato 720×1280 no X55) |
| **GPU** | Mali (Panfrost) com GLES 2.0 como piso |
| **energia** | bateria; o que esquenta ou drena reprova mesmo que o fps agrade |

| O PC (`x86_64`) **é** | O PC **não é** |
| --- | --- |
| bancada de `cargo test`, `cargo clippy` e `cargo build` | plataforma de entrega |
| gerador de quadro offscreen (`SDL_VIDEODRIVER=offscreen`) | alvo de pacote, instalador ou loja |
| A/B de desempenho (`--json`, `--benchmark`) | prova de que "está pronto" |
| ensaio dos caminhos do aparelho (`GIOCHI_INPUT_DIR`, `GIOCHI_MAPA_BOTOES`, `GIOCHI_VEU=0`) | desculpa para código que só existe no PC |
| lugar de onde se faz `scp`/`ssh` para o aparelho | o que o jogador vê |

Consequências que valem como regra:

- **Não se cria artefato de PC**: nada de instalador, `.desktop`, AppImage,
  flatpak, pacote de distribuição, alvo Windows/macOS. Um binário `x86_64` no
  repositório é erro — o `bin/` é `aarch64`, e é `strip`ado. Conferido nos
  quatro jogos: `file */bin/giochi-*` responde `ARM aarch64` em todos, e o
  `NEEDED` é só `libSDL2*`, `libc`, `libm` e `libgcc_s`.
- **Documentação de PC é rotulada como bancada.** `cargo run` no README existe
  para medir; tem de estar dito que é desenvolvimento. Captura de tela do PC é
  diagnóstico, não aceitação.
- **Um caminho de código que só funciona no PC não serve.** O teclado é atalho
  de desenvolvimento; toda ação precisa de botão equivalente — foi o que a
  revisão de controles do `neon-drift` teve de corrigir depois do fato (LAN,
  escala de render e overlay eram inalcançáveis num handheld).
- **Aceitação é medida no aparelho**, com o binário instalado: `--quadro` no
  painel real, `--json` de uma corrida real, e o `giochi-launcher` do ciclo de
  vida. Foi assim que se pegaram o HUD girado, o `libpng` ausente e o teto de
  59,6 fps por vblank.
- **Fallback de PC é fallback, não caminho principal.** O `neon-drift` mantém o
  caminho do SDL porque ele também é o degrau 2 do contrato de entrada num
  aparelho cujo evdev não abra — não porque o PC seja alvo.
- **Nada de "depois eu adapto para o aparelho".** Se a decisão depende de
  `x86_64` (float de 80 bits, `mmap` diferente, tamanho de página, `libc` de
  desktop), ela não vale como decisão até rodar no alvo.

#### Auditoria: o que ainda depende de teclado ou mouse

Medido em 17/11/2026, procurando ação sem botão equivalente. Uma linha por jogo,
com o arquivo e a linha da pendência — é o que a próxima sessão precisa para não
repetir a busca.

| Jogo | Situação | Pendência |
| --- | --- | --- |
| `neon-drift` | **completo no controle**: menu do título (mapa, dificuldade, escala, perfil, LAN, jogar), corrida e resultado | — (teclado é bancada, e cada tecla tem botão) |
| `giochi-tower` | **paridade**: ataque, duas habilidades, item rápido, loja e pausa têm botão (`src/engine_bridge/input.rs`) | — (teclado é alternativa, não caminho único) |
| `cobrinha` | jogo no controle: direcional, A/START, B/SELECT | **overlay de diagnóstico só no `F1`** — `crates/ui-sdl/src/main.rs:647`, sem botão equivalente |
| `giochi-defender` | órbita no direcional e no analógico direito; sair pelo `B` no menu | **zoom só na roda do mouse** — `src/main.rs:893`; `camera.zoom` não é chamado por nenhum caminho de controle |

As duas pendências são do mesmo tipo: uma capacidade que existe e não tem como
ser alcançada com o aparelho na mão. Elas **não** foram corrigidas nesta sessão
porque mudam controles já documentados dos dois jogos e pedem verificação no
aparelho; ficam registradas aqui e no README de cada um.

E o corolário que fecha a regra: **um pedido para "deixar no PC" é bancada,
não escopo.** O dono pode pedir uma cópia local para experimentar; ela vive fora
do repositório, não é versionada e não muda o alvo.

---

### 4.2 A rotação é do toolkit — o jogo não gira o próprio conteúdo

Desde a imagem `1263fc6` do `GIOCHI-SYSTEM` (patch `b4f2244`, 05/12/2026) o
`libSDL2` lê a propriedade DRM `panel orientation` e **apresenta o quadro
girado**: num painel 720×1280 o app recebe uma janela **1280×720**. Quem gira
de novo fica **180° fora** — pior que o defeito original, e com o sintoma
apontando para o sistema.

A regra, e ela vale para qualquer jogo novo:

1. **o app não gira o próprio conteúdo enquanto rodar por SDL2**;
2. a última palavra é o formato da **janela** que o SDL entregou, não o que
   `/etc/giochi/rotacao` ou `fbcon/rotate` declaram — arquivo é intenção, janela
   é fato;
3. numa imagem **sem** o patch a janela é o painel (retrato) e o jogo gira como
   antes: a guarda não pode ser um `if` de imagem.

Medido no X55 em 13/12/2026 (imagem `1263fc6`):

| Jogo | Antes | Depois |
| --- | --- | --- |
| `neon-drift` | `rotação Ccw90 (sistema (fbcon/rotate))`, projeto **720×1280** dentro de 1280×720 | `rotação Nenhuma (janela paisagem (o toolkit girou))`, projeto 1280×720 |
| `cobrinha` | mesma cadeia (o `ui-sdl` é cópia deliberada) | `projeto 1280x720, rotação Nenhuma (...)` |
| `giochi-tower`, `giochi-defender` | `WARN ... the picture will be turned` | `INFO ... the toolkit rotated the present and delivers a landscape mode` |

Onde está: `crates/ui-sdl/src/video.rs::aplicar_guarda` (cobrinha e neon-drift)
e `vendor/giochi-engine/src/platform/sdl.rs` (tower e defender — **adição
local** deste vendor, declarada nos três lugares do §2 e proposta ao
`GIOCHI-ENGINE-3D`). O recorte das regras de engenharia adotadas, com o que
**não** foi testado em cada jogo, é [`docs/regras.md`](./docs/regras.md).

## 5. As citações `AGENTS.md §NN` espalhadas no código

O código tem comentários do tipo `(AGENTS.md §24)` ou `(regra R1 do §25)`. Esses
números apontam para o documento que vivia em `GIOCHI-APP`, quando os jogos
moravam lá. **Não use esse ficheiro como referência direta hoje**: ele continua a
existir, mas foi compactado (commit `f66a92e`, "AGENTS.md compactado") — passou
de 45 secções para 18, e o conteúdo foi **renumerado**, não preservado nos mesmos
números.

Há dois desfechos, e os dois aparecem no código:

| Caso | Exemplo | Onde está hoje |
| --- | --- | --- |
| conteúdo **migrou** | `giochi-defender/src/input_evdev.rs` cita `§12` para "entrada por evdev, não por SDL gamepad" | `GIOCHI-APP/AGENTS.md` **§6.3**, com o mesmo título |
| número **reutilizado** para outra coisa | `neon-drift/cena3d.rs` e `giochi-tower/{menu,render}.rs` citam `§12` para rotação de HUD e rótulo de menu que anunciava a ação errada | o `§12` de hoje chama-se "Ambientes medidos" e é uma tabela de SoCs — **assunto diferente** |

O segundo caso é o perigoso: a citação resolve, mas para o sítio errado. Os
números antigos só existem em `git log`:

```bash
git -C ../GIOCHI-APP show 391a3f1:AGENTS.md | sed -n '760p'   # §12 antigo
```

Regra: **não reescrever essas citações em massa.** Elas carregam o número da
medição original (e a data), que é a única pista de qual decisão é. Se tocar num
ficheiro que tem uma citação:

- a citação fica;
- se o assunto for explicado no `README.md` do jogo, acrescentar a referência ao
  lado (`AGENTS.md §24 · ver README "Texturas"`);
- **R1 continua a significar o mesmo**: o `vendor/` é cópia, não se edita.

Distribuição atual, fora do `vendor/`: `giochi-tower` 10, `giochi-defender` 4,
`neon-drift` 3, `cobrinha` **0** (foi reescrito de raiz e não herdou citações).
Note que `GDD §12` **não** é a mesma coisa — é o documento de design do jogo, e
esse continua válido.

---

## 6. Estrutura

Há **dois** layouts, e não é dívida a resolver agora — são decisões tomadas em
momentos diferentes, e as duas funcionam:

| Layout | Jogos | Por quê |
| --- | --- | --- |
| **dois crates** (`crates/core` + `crates/ui-sdl`) | `cobrinha`, `neon-drift` | `core` não linka SDL: os testes de regra correm sem ecrã |
| **crate único** (`src/` com módulos) | `giochi-tower`, `giochi-defender` | mais antigos, já separam por módulo (`game/`, `net/`, `ui/`) dentro do mesmo crate |

```text
< jogo >/
├── Cargo.toml          workspace do jogo; `exclude = ["vendor"]`
├── metadata.json       catálogo do aparelho (title, version, entrypoint…)
├── README.md           o relatório do jogo: defeitos, medições, decisões
├── bin/giochi-<nome>   binário aarch64 instalado no aparelho
├── crates/{core,ui-sdl}/   (só cobrinha e neon-drift)
│   ou src/{game,net,ui}/   (só giochi-tower e giochi-defender)
├── vendor/             engine (COPIA — ver R1)
├── assets/             modelos, shaders, texturas
└── scripts/            geradores `.mjs` (cobrinha, neon-drift, giochi-tower)
```

Nem todos têm tudo: o `giochi-defender` não tem `scripts/` (tem `benches/`), e
os `assets/` variam de conteúdo. O que **todos** têm é `Cargo.toml`,
`metadata.json`, `README.md`, `bin/` e `vendor/` — se faltar um destes cinco,
algo está errado com a instalação, não com a documentação.

A regra não é o número de crates: **regra de jogo sem SDL, plataforma com SDL**.
Num crate único isso é por módulo; em dois crates, por dependência. Sintoma que
só aparece com janela aberta pertence à camada de plataforma, em qualquer dos
dois casos.

---

## 7. Comandos

```bash
# testar um jogo (é o comando de verificação; rodar antes de dizer "acabou")
cd <jogo> && cargo test

# gerar um quadro sem tela — bancada, não entrega (R4)
SDL_VIDEODRIVER=offscreen SDL_AUDIODRIVER=dummy \
  ./target/release/giochi-<nome> --quadro /tmp/q.bmp --json

# compilar para o aparelho (aarch64, pkg-config cruzado) — ESTE é o que se entrega
export PKG_CONFIG_ALLOW_CROSS=1
export PKG_CONFIG_LIBDIR=$HOME/.cache/giochi-arm64/pkgconfig
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=$HOME/.cache/giochi-arm64/cc-aarch64.sh
export CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc
export RUSTFLAGS="-L $HOME/.cache/giochi-arm64/devlibs -L $HOME/.cache/giochi-arm64/sysroot/usr/aarch64-linux-gnu/lib"
cargo build --release --target aarch64-unknown-linux-gnu
cp target/aarch64-unknown-linux-gnu/release/giochi-<nome> bin/
strip bin/giochi-<nome>        # o binário versionado é stripado

# conferir as dependências do binário (tem de ser só libSDL2*/libc/libm/libgcc_s)
aarch64-linux-gnu-objdump -p bin/giochi-<nome> | grep NEEDED
```

**`sdl2-sys` em build bundled falha neste ambiente** (o CMake 4 recusa a
`CMakeLists.txt` antiga do SDL). Quando o `vendor/` for compilado sozinho:

```bash
cargo build --manifest-path vendor/Cargo.toml --no-default-features --features sdl2-system
```

Os quatro jogos pedem `sdl2-system` — nos de crate único no `Cargo.toml` da raiz;
nos de dois crates, em `crates/ui-sdl/Cargo.toml`. O problema do CMake só aparece
ao compilar o workspace do `vendor/` **diretamente**, porque aí ninguém pediu a
feature e vale o `default` (`sdl2-bundled`).

---

## 8. Vendor: atualizar e o que nunca fazer

Atualizar a engine de um jogo é **copiar de novo**, de propósito, e num commit
que diz isso. A atualização pendente (todas as cópias → `v0.5.4`) tem plano,
ordem e critério de pronto em [`docs/ENGINE-UPDATE.md`](./docs/ENGINE-UPDATE.md).

```bash
git -C ../GIOCHI-ENGINE-3D archive <commit> giochi-engine giochi-engine-3d \
  | tar -x -C vendor/
```

| Regra | Motivo |
| --- | --- |
| Copiar por `git archive`/`rsync`, nunca por edição à mão | é o que mantém o `vendor/` auditável contra um commit |
| `--exclude target`, e nunca versionar `vendor/target` | cache de build não é fonte |
| Reescrever `vendor/Cargo.toml` (versão, `rust-version`, `glam`/`glow`) | o snapshot precisa de fechar com o código que chama — ver §9 |
| Reaplicar as adições locais declaradas (§2) | sem isso a sincronização apaga-as |
| Rodar `cargo test` do jogo depois | é o único sinal de que a cópia serve |

---

## 9. Verificar é medir, não afirmar

O padrão da casa, e o que os `README.md` dos jogos fazem: **número antes,
número depois**, com o comando ao lado. Sem isso não há correção — há opinião.

| Afirmação | Como se prova aqui |
| --- | --- |
| "o quadro mudou" | `--quadro x.bmp` (todos) + contagem de cores distintas / % de pixels diferentes |
| "o carro saiu do lugar" | `neon-drift --json`: `s`, `velocidade`, `largou`, `progresso` |
| "a LAN funciona" | dois processos reais, host + cliente, e ler o estado dos dois |
| "esta peça custa X ms" | `--json` no `cobrinha`/`neon-drift` (traz `fps`, `ms_cpu`, `desenhos`, `vertices`); `--benchmark` no `giochi-tower`/`giochi-defender` |
| "o defeito não volta" | teste que **falha** no código antigo; provar a falha, não só o passar |

As interfaces de medição **não são as mesmas** nos quatro jogos: os dois de dois
crates expõem `--json` (uma linha de máquina) e os dois de crate único expõem
`--benchmark` (relatório de FPS). Antes de escrever um comando num README,
confira qual o jogo tem — um `--json` copiado para o `giochi-tower` é um erro de
argumento, não uma medição.

Corolário: um teste que passa contra o código com o defeito **não** testa o
defeito. Antes de fechar uma correção, desligar a correção e ver o teste falhar.
Foi assim que se descobriu que o teste de ida-e-volta do `giochi-net` só usava
coordenadas positivas — passava com o bug presente.

Ferramentas que já falharam neste ambiente: `pkill`/`killall` (proibidos; usar
`kill <PID>`), `PIL`/ImageMagick ausentes (BMP reinterpretado à mão), `sdl2`
bundled (§7). Não vale a pena insistir nelas.

---

## 10. O que este repositório não faz

- **Não** publica a imagem do aparelho — isso é `GIOCHI-OS`/`GIOCHI-SYSTEM`.
- **Não** tem o código da engine — só cópias vendorizadas, de commits nomeados.
- **Não** é workspace único: cada jogo tem `Cargo.lock` próprio, de propósito,
  para uma atualização de engine num jogo não arrastar os outros.
- **Não** escreve em repositório alheio (R1), nem para corrigir um defeito de um
  caractere, nem para apagar um temporário. Qualquer alteração que precise de ser
  feita lá fora vira **issue** com reprodução (R2) — o repositório dos outros é
  somente leitura.
- **Não** entrega para o PC, e **não** é um projeto de PC: os quatro jogos são
  para handhelds (R4). O PC é bancada de medição e de teste sem ecrã — nada de
  instalador, `.desktop`, AppImage, flatpak ou alvo Windows/macOS.
- **Não** aceita "funciona no PC" como pronto. Aceitação é `--quadro` no painel
  real e `--json` de uma corrida no aparelho (R3 e R4).

---

## 11. Issues abertas noutros repositórios

Registar aqui o que saiu daqui por R2, para a próxima sessão não repetir o
diagnóstico nem abrir issue duplicada.

| Repositório | Tema | Estado |
| --- | --- | --- |
| `GIOCHI-ENGINE-3D` | o aviso de rotação da plataforma (`platform/sdl.rs:230`) virou mentira: o toolkit gira e a engine desenha certo | [`#26`](https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D/issues/26) — **aberta em 13/12/2026** com o patch, o antes/depois medido no X55 e o impacto nos quatro jogos. Enquanto não sobe, o aviso é **adição local** nos quatro `vendor/` |
| `GIOCHI-SYSTEM` | `giochi-orientacao` ainda diz que os apps giram o conteúdo — nesta imagem é o `libSDL2` que gira | [`#23`](https://github.com/xtrempkch-droid/GIOCHI-SYSTEM/issues/23) — **aberta em 13/12/2026**, com a saída da ferramenta e o `strings` do SDL2 lado a lado |
| `GIOCHI-APP` | `.giochi` não leva `config/` nem `assets/`; `giochi-tower` instalado pela loja não abre | corpo pronto, **a submeter** |
| `GIOCHI-SYSTEM` | `/run/giochi` não existe no arranque: o `touch .../dev-free-console` do README do `neon-drift` falha sem `mkdir -p`, e o DRM não é libertado | **confirmado de novo** no X55 e no R35S em 03/12/2026 (nos dois foi preciso `mkdir -p /run/giochi` antes do `touch`); corpo pronto, **a submeter** |
| `GIOCHI-SYSTEM` | ~~o flip do KMSDRM soma ao desenho~~ — **era o jogo**: `relogio.rs` dormia `intervalo` com o quadro atrasado, +13,3 ms por quadro | [`#20`](https://github.com/xtrempkch-droid/GIOCHI-SYSTEM/issues/20) — a sonda da equipa dona (`scripts/kmsdrm-flip-probe.{c,sh}`) provou o *pipelining* e expôs o defeito; **corrigido no `neon-drift`** (R35S 30,9 → 41,0 fps). Resposta na issue. Só a rotação por pixel no X55 fica em aberto |

O corpo do flip **está versionado** em
`neon-drift/docs/PENDENCIA-PLATAFORMA-FLIP.md` (é o que a `#20` reproduz). Os
outros dois estavam numa pasta de sessão do agente que **não sobreviveu** — quem
for submetê-los tem de os reescrever a partir do que está nesta tabela e nos
`README.md` dos jogos. Cada um segue os seis campos
da [R2](#3-r2--qualquer-alteração-fora-daqui-vira-issue).

### Como abrir e fechar issue (medido em 13/12/2026)

**O `gh` funciona.** Autenticado por keyring na conta `xtrempkch-droid`, com os
escopos `gist`, `read:org` e `repo`; `gh issue create --body-file` e `gh issue
close --reason completed` correram de ponta a ponta neste dia, e as issues
`GIOCHI-ENGINE-3D#26`, `GIOCHI-SYSTEM#23` e o fecho de `#2`, `#6` e `#7` daqui
saíram por ele.

Isto **corrige** a nota de 15/11/2026, que dava a criação por impossível sem um
clique no formulário do VS Code: era verdade para o MCP daquela sessão, não para
o `gh` de hoje. O caminho que sobrava — deixar o corpo num arquivo para a sessão
seguinte — continua valendo como reserva (é o que o `GIOCHI-APP` faz), mas o
entregável de R2 volta a ser **a issue**, não o rascunho.

Um cuidado que não muda: **escrever em repositório alheio é só a issue**. `gh`
também sabe fazer `pr create`, `push` e `api` — nada disso vale contra R1.

A equipa do `GIOCHI-APP` chegou à mesma conclusão no mesmo dia e resolveu-a à
maneira dela: `GIOCHI-APP/docs/issues-para-outros-repos.md` guarda os corpos que
ela deve aos vizinhos (quatro, em 15/11/2026), com a tabela de gravidade. Vale a
pena ler antes de abrir algo para `GIOCHI-SYSTEM` ou `GIOCHI-OS` — pode já estar
lá, e issue duplicada queima a atenção de quem a recebe.

### Workaround enquanto a correção não vem

Manual, no aparelho, e **não se versiona** — é precisamente o que R1 proíbe fazer
no repositório dos outros:

```bash
# giochi-tower instalado pela loja: falta o que ele lê do disco
cd <jogos>/giochi-tower && tar -czf /tmp/d.tgz config assets
scp /tmp/d.tgz root@$APARELHO:/tmp/
ssh root@$APARELHO 'cd /user/apps/giochi-tower && tar -xzf /tmp/d.tgz'

# DRM preso pelo launcher no ciclo de captura
ssh root@$APARELHO 'mkdir -p /run/giochi && touch /run/giochi/dev-free-console
  kill $(pgrep -x giochi-launcher)'
# ...e no fim, sempre:
bash scripts/aparelho.sh subir
```

Quando a issue for resolvida a montante, a sincronização do `vendor/` (ou a
imagem nova) é que tira este registo daqui — e a linha da tabela muda de estado.

---

## 12. Ferramentas de diagnóstico

Ficam em [`tools/`](./tools) e seguem o padrão do sistema (`metadata.json` +
`capa.png` + `bin/`), o que as torna instaláveis como app pela loja.

| Ferramenta | O que faz |
| --- | --- |
| `tools/testa-botoes` | Pede os botões **um de cada vez** e confirma cada um contra o `/etc/giochi/buttons.map`; grava o veredicto em `pressoes.log`. Desenha no `/dev/fb0`, que não pede DRM master: corre **com o launcher vivo** |

O `giochi-buttons` do GIOCHI-SYSTEM já diz o que o kernel emite, mas escreve no
terminal — e num handheld não há terminal visível. O `testa-botoes` é o que
faltava entre "o kernel emite o código" e "o jogo reage".

**A coluna do mapa é a que importa.** Foi ela que teria mostrado em segundos o
defeito do `cobrinha` (1.1.2): o mapa diz `a = BTN_EAST`, o jogo dizia
`BTN_SOUTH` = A, e a tela mostra `A` e `305` juntos.

### O log é o entregável, não a captura de tela

Tentar ler a tela por SSH custou uma sessão inteira e não funcionou: o `/dev/fb0`
sob KMSDRM devolve lixo, o `--dump-frame` do launcher abre outro processo, e duas
capturas com e sem o app deram **0 pixels de diferença**. A sequência guiada
resolve o mesmo problema pelo lado certo — quem tem o aparelho na mão prime os
botões, e o que se lê é texto:

```text
A codigo=305 no=Giochi Gamepad | A esperado=305 obtido=305 OK
B codigo=304 no=Giochi Gamepad | B esperado=305 obtido=304 ERRO (veio A)
FIM 10/10 ok, 0 erro(s)
```

Fica em `/user/apps/testa-botoes/pressoes.log` (ao lado do binário, para
sobreviver a reinício; `/tmp` só como último recurso). Um botão que nunca chega
não trava: ao terceiro erro o passo é dado por perdido e a sequência segue, para
que uma passada dê veredicto sobre **todos** os botões.

**Premissa de uso: quem usa o aparelho não tem SSH aberto, e quem lê o log não
está lá na hora.** O ficheiro tem de bastar-se. Por isso cada linha leva hora,
`pedia=` (o que a tela estava a pedir), `veio=` (o botão), `codigo=`, `no=`
(contrato ou driver) e o veredicto já calculado; e o fecho diz `FIM n/total` ou
`interrompido em n/total`. A ausência das duas linhas de fecho é a única
informação que um `SIGKILL` permite.

Não vale a pena tentar acompanhar em tempo real por SSH: o aparelho está na mão
de quem joga, e uma sessão aberta a ler `stderr` enquanto se prime mede a minha
latência, não a do aparelho.

### A rotação do painel não vem do framebuffer

O painel do X55 é **720×1280 em retrato** e o aparelho usa-se na horizontal, com
`fbcon=rotate:3` no `/proc/cmdline`. Essa rotação vale para o console do kernel,
**não** para quem escreve no `/dev/fb0`: escrito directamente, o texto sai
deitado. A ferramenta lê o `fbcon=rotate:N` e roda o quadro ao gravar.

Medido no X55 em 17/11/2026: sem rodar, a barra de progresso corria ao longo da
altura; com a rotação 3, o quadro físico tem o texto rodado 90° e é isso que o
faz aparecer direito para quem segura o aparelho na horizontal. No R35S o
`fbcon=rotate` **não foi medido** (o aparelho estava desligado quando isto se
escreveu); a leitura do `/proc/cmdline` é a mesma nos dois, e num painel 640×480
já em paisagem o valor esperado é 0 — que é identidade.

### Verificar a ferramenta sem mãos no aparelho

Um injetor uinput que se chama `Giochi Gamepad` é o único nó do contrato quando
o `giochi-gamepad` está parado, e por isso serve de entrada de prova. O que não
é óbvio é **ler o resultado**: o `/dev/fb0` do R35S é **640×480, stride 2560,
32 bpp** (confirmado com `fbset` e `/sys/class/graphics/fb0/{virtual_size,stride}`),
e um dump de 1 228 800 B dá exactamente 480 linhas. Interpretar a imagem com a
largura errada — 720, do painel do X55 — desalinha cada linha e o texto sai
ilegível; foi o que aconteceu antes de se medir a geometria.

Medido assim, com `A` (305) e `UP` (544) premidos ao mesmo tempo: a tela mostra
`A+UP`, caixa de `x 248..385` (138 px, o que `largura_texto("A+UP", 6)` prevê),
e `ULTIMO: UP` em baixo. O combo é o caso que uma captura de um só botão não
cobre, e é o que interessa ao `neon-drift`, onde duas fontes de entrada se somam.

**Antes de optimizar, medir o que o utilizador quer dizer.** O sintoma
reportado foi "a resposta é tão demorada que não dá para saber qual botão estou
apertando". A medição mostrou **3,2 ms por quadro** — o desenho não era lento. O
defeito era o layout: o botão premido estava em escala 4 e desaparecia ao largar,
enquanto o pedido da sequência ocupava o lugar de honra em escala 7. A
informação ia-se com o dedo.

O que era lento de facto: o laço redesenhava e escrevia o framebuffer inteiro a
cada 33 ms com a tela parada (1,2 MB no R35S, 3,6 MB no X55, mais um `malloc`
por quadro no X55). Agora só desenha quando o estado muda — **0 quadros** com a
tela parada, contra ~30 por segundo antes.

Corolário que vale para os jogos: "está lento" pode ser "está a mostrar a coisa
errada no lugar errado". Medir o custo do quadro é o primeiro passo, mas o
segundo é perguntar **o que** a tela mostra e por quanto tempo.

**O nó do contrato pode aparecer depois do app.** Medido no X55 em 17/11/2026,
no arranque pela loja: o launcher lança o app antes de o `giochi-gamepad` criar o
nó virtual, e a ferramenta lia `gpio-keys-control`. Ela agora volta a procurar a
cada 2 s enquanto não houver contrato — mas a lição vale para os **jogos**, que
abrem os nós uma vez no arranque e não re-procuram: um jogo lançado muito cedo
fica a ler os nós do driver.

**Cuidado ao matar o `giochi-gamepad` para o teste:** ele não volta sozinho
enquanto o `dev-free-console` existir, e depois de o apagar é preciso reiniciá-lo
por `/etc/init.d/S52gamepad`. Medido no X55: ficou morto, e a ferramenta passou a
ler os nós físicos (`rk805 pwrkey`, `adc-joystick`, `gpio-keys-control`) em vez do
contrato — o log mostrava `no=r36s_Gamepad`, que é o sintoma.

---

## 13. Pendências internas (não são issues — o código é nosso)

| Item | Estado |
| --- | --- |
| ~~`neon-drift` soma a máscara do evdev à do `SDL_GameController`~~ | **corrigido** (issue #2): `entrada_jogo::dono` escolhe **uma** fonte por quadro e `mascara_dos_botoes` nunca soma; a máscara do contrato é separada da física (`evdev::Botoes`), e o `--json` publica `botoes_de` |
| `giochi-defender` abria todos os `event*` | **corrigido em 13/12/2026** (issue #2): `input_evdev::escolher_fonte` abre só o `Giochi Gamepad` quando existe, com teste; medido no X55 |
| `cobrinha`: overlay de diagnóstico só no `F1` | num handheld é inalcançável (pendência R4 registada no README do jogo) |
| `neon-drift`: fixa códigos de botão em vez de ler o `buttons.map` | hoje acerta por construção, mas um aparelho que troque `a`/`b` no mapa quebrá-lo-ia — ver abaixo |
| **`target/` está versionado** em `cobrinha` (4 803), `giochi-tower` (9 132) e `neon-drift` (9 139) — 22 074 ficheiros de cache de build no índice | contradiz directamente o [§8](#8-vendor-atualizar-e-o-que-nunca-fazer) ("cache de build não é fonte"). Não se corrige a meio de outra tarefa: são 22 mil `git rm --cached` num commit próprio, e `cobrinha`/`neon-drift` também não têm `.gitignore` para impedir o retorno |

### O que **não** é pendência, e por quê

Nenhum dos outros três jogos tem o defeito de `a`/`b` trocados, apesar de o
`defender` e o `cobrinha` enumerarem todos os nós (o tower usa o gamepad da
engine). Cada um escapou por um motivo diferente, e vale registá-los porque
explicam por que só o `cobrinha` quebrou:

- o `defender` guarda **nível** por código (`pressionado.insert(codigo, valor)`),
  e deriva as bordas comparando com o quadro anterior. Evento duplicado escreve
  o mesmo valor na mesma chave — é idempotente. Medido no R35S pelo dono: os
  botões funcionam. Ele também lê o `/etc/giochi/buttons.map` por **nome**
  (`nivel("a")`, `nivel("b")`), então nunca sofreu a troca de `a`/`b`;
- o `neon-drift` fixa códigos, mas nomeia-os pela **direção física** (`LESTE` =
  305, `SUL` = 304) e mapeia `LESTE` → acelerar/aceitar, `SUL` → frear. Com o
  mapa do sistema (`a = BTN_EAST`, `b = BTN_SOUTH`) isso dá `a` = acelerar e
  `b` = frear, que é o que o jogador espera. Acertou por construção, não por ler
  o contrato — um aparelho que troque `a`/`b` no mapa quebrá-lo-ia;
- o `cobrinha` empurrava **ações** para uma fila, e **fixava os códigos**
  (`BTN_SOUTH` = confirmar). A troca de `a`/`b` do mapa do sistema quebrava-o, e
  não quebrava o `defender`. Corrigido em 17/11/2026 (1.1.2): passou a ler o
  mapa.

**A lição**: enumerar todos os nós é desperdício, mas o que quebra um jogo é
**fixar código de hardware** em vez de ler o contrato. Antes de "corrigir" o
`defender`, medir se ele está quebrado — o modelo de consumo salva-o.
