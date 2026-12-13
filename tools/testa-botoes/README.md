# Testa Botões

Mostra **na tela do aparelho** qual botão está a ser premido — e no fim diz, na
tela e no log, **quais botões foram apertados**.

Reescrito sobre a **GIOCHI-ENGINE 3D** (`giochi-engine-3d` 0.5.1): a janela é a
mesma dos jogos (SDL2, KMSDRM no aparelho, X11 no PC), o quadro é composto por
GLES 2.0 e por isso o app **roda e é visível no PC** antes de ir para o console.

```text
GIOCHI TESTA BOTOES v1.0.0                      nenhuma  KMSDRM
──────────────────────────────────────────────────────────────
┌────────────────────────────────────────────────────────────┐
│                            A                        #1     │  ← último botão premido
└────────────────────────────────────────────────────────────┘
                       AGORA: A                 ← o que está com o dedo
                   PRIMA: B                     ← o que a sequência pede
                      OK                        ← veredicto do passo anterior
                 1/10   0 erro(s)
              ██░░░░░░░░░░░░░░░░░░░░
                APERTADOS: A B
──────────────────────────────────────────────────────────────
NO: Giochi Gamepad
A 305  B 304  X 307  Y 308  START 315  SELECT 314  UP 544
SAIR: fechar a janela / SIGTERM do launcher   LOG: pressoes.log
```

## O que mudou na versão 1.0.0

| | 0.6.0 (framebuffer) | 1.0.0 (engine 3D) |
| --- | --- | --- |
| desenho | escrita direta em `/dev/fb0` | GLES 2.0 pela `giochi-engine-3d` |
| janela | — (só console) | SDL2: KMSDRM no aparelho, X11/Wayland no PC |
| texto | fonte 5×7 rasterizada à mão no buffer | a mesma fonte 5×7, como **geometria** |
| rotação | rodava os bytes antes de gravar | os retângulos giram; o texto gira junto |
| no PC | não abria (`/dev/fb0` ausente) | abre, mede-se e grava-se `--quadro` |
| log de fim | `interrompido em 3/10` | `interrompido em 3/10` **+ `--- apertados:`** |
| binário aarch64 | — | **557 520 B** (stripado, só `libSDL2`+libc) |

O que se manteve, porque era o que a ferramenta tinha de bom: leitura de evdev
**direto** (para mostrar o código do kernel), o mapa do `/etc/giochi/buttons.map`
como fonte dos nomes, o último botão **grande e persistente**, a sequência guiada
e o log com `flush` por linha.

## O log: é aqui que a pergunta é respondida

O ficheiro é `pressoes.log`, ao lado do binário (`$TESTA_BOTOES_LOG` muda o
caminho). Cada pressão é uma linha; o fecho tem **três linhas**, e a do meio é a
lista de botões apertados:

```text
=== 04:45:01 arranque v1.0.0 motor=giochi-engine-3d 0.5.1 driver=x11 painel=640x480 desenho=640x480 rotacao=nenhuma passos=10
--- 04:45:01 fontes=[errado] (sem contrato ainda)
04:45:01 pedia=A veio=B codigo=304 no=errado | A esperado=305 obtido=304 ERRO (veio B)
04:45:01 pedia=A veio=B codigo=304 no=errado | A esperado=305 obtido=304 ERRO (veio B) | A NAO CHEGOU apos 3 tentativas, seguindo
04:45:01 pedia=B veio=A codigo=305 no=errado | B esperado=304 obtido=305 ERRO (veio A)
=== 04:45:01 fim dos quadros: 0/10 ok, 4 erro(s) em 0.1 s
--- apertados: B(304) x3, A(305) x1
--- veredicto: A=NAO CHEGOU | B=ERRO | X=NAO TESTADO | ... | SELECT=NAO TESTADO
```

| Linha | O que responde |
| --- | --- |
| `=== … arranque` | em que aparelho, que painel, que motor, que versão |
| `pedia=… veio=… codigo=… no=…` | qual botão chegou, de que nó, com que código, e o que a tela pedia |
| `=== … fim/interrompido` | até onde a sequência chegou e em quanto tempo |
| **`--- apertados:`** | **quais botões foram apertados**, o código de cada um e quantas vezes |
| `--- veredicto:` | o resultado de cada passo: `OK`, `ERRO`, `NAO CHEGOU`, `NAO TESTADO` |

O bloco é escrito **quando a sequência termina** — não à espera de o utilizador
sair — e outra vez quando o app fecha por `SIGTERM`/`SIGINT`/`SIGHUP` (o
launcher manda os três). Se o ficheiro terminar sem `=== … fim` **nem**
`=== … interrompido`, o processo foi morto com `SIGKILL`: é a única coisa que um
app não consegue registar.

Um botão que nunca chega **não trava a sequência**: ao terceiro erro no mesmo
passo ele é dado por perdido (`NAO CHEGOU`) e a sequência segue. Uma passada
completa dá veredicto para todos os botões.

## A letra grande tem de sobreviver ao dedo

O último botão premido fica em **escala grande e persiste** depois de largar.
`AGORA:` em pequeno diz o que está a ser segurado neste instante, e `PRIMA:` diz
o que a sequência quer. A hierarquia é essa de propósito: quem testa prime, olha
para a tela, e já largou — a informação não pode ir-se com o dedo.

O `#7` no canto do cartão é o contador de pressões. Sem ele, premir o mesmo botão
duas vezes e não premir nada davam exactamente a mesma imagem.

## Como se mede (no PC, sem aparelho)

O app aceita eventos de um **ficheiro comum** em vez de `/dev/input`, o que
permite ensaiar a sequência inteira sem dedo:

```bash
python3 - <<'PY'
import struct
ev = lambda c, v: struct.pack('<qqHHi', 0, 0, 1, c, v)   # timeval, EV_KEY, código, valor
open('/tmp/eventos','wb').write(b''.join(ev(c,1)+ev(c,0) for c in (305,304,307,308,544,545,546,547,315,314)))
PY
printf 'a=BTN_EAST\nb=BTN_SOUTH\nx=BTN_NORTH\ny=BTN_WEST\nup=BTN_DPAD_UP\ndown=BTN_DPAD_DOWN\n' > /tmp/buttons.map
printf 'left=BTN_DPAD_LEFT\nright=BTN_DPAD_RIGHT\nstart=BTN_START\nselect=BTN_SELECT\n' >> /tmp/buttons.map

GIOCHI_BUTTONS_MAP=/tmp/buttons.map TESTA_BOTOES_INPUT=/tmp/eventos \
TESTA_BOTOES_LOG=/tmp/pressoes.log \
  cargo run -- --tamanho 640x480 --quadro /tmp/quadro.bmp --quadros 4
```

Medido em 18/11/2026 no PC (AMD RX 580, driver x11, build `--release`), com os
eventos a chegar **um a um** por um FIFO em vez de todos de uma vez:

| | 640×480 | 1280×720 | painel 720×1280 girado |
| --- | --- | --- | --- |
| quadros desenhados | 240 | 240 | 240 |
| reconstruções da malha | **20** | 20 | 20 |
| custo médio por reconstrução | **1,03 ms** | 1,09 ms | 0,99 ms |
| quadros com a tela parada que reconstroem | **0** | 0 | 0 |

As 20 reconstruções são exactamente as 20 mudanças de estado (dez pressões e dez
soltas): a malha só é reconstruída quando o estado muda — uma impressão digital
FNV-1a do que a tela mostra. Entre mudanças o app só re-apresenta o quadro
anterior.

## Uso no aparelho

1. Abrir **Testa Botões** na aba de apps.
2. Premir os botões que a tela pedir, na ordem.
3. Quando aparecer `SEQUENCIA COMPLETA`, sair do app.
4. Ler `/user/apps/testa-botoes/pressoes.log`.

O log também vai para o `stderr`, mas **não dependa disso**: no aparelho o
`stderr` de um app lançado pela loja não vai a lado nenhum. O ficheiro é o canal.

### O nó do contrato pode aparecer depois

No arranque pela loja, o launcher sobe e lança o app **antes** de o
`giochi-gamepad` ter criado o nó virtual dele. Enquanto não houver
**`Giochi Gamepad`**, a ferramenta lê os nós físicos e volta a procurar a cada
2 s; quando ele aparece, passa a ler só o contrato (o mesmo critério dos jogos,
para medir o que o jogo vê) e regista a troca no log:

```text
testa-botoes: `Giochi Gamepad` ainda não existe — lendo os nós físicos e à espera
testa-botoes: a ler gpio-keys-control
testa-botoes: `Giochi Gamepad` apareceu — passando a ler o contrato
--- 00:11:29 fonte=Giochi Gamepad (contrato apareceu; antes lia os nós físicos)
```

## Opções

| Opção | Para quê |
| --- | --- |
| *(nenhuma)* | fullscreen no painel, sequência guiada, log ao lado do binário |
| `--livre` | não pede botões; só mostra o que se prime (para um botão fora do mapa) |
| `--tamanho LxA` | janela desse tamanho em vez de fullscreen (dev e captura) |
| `--quadro ARQ.bmp` | grava o último quadro em BMP de 32 bpp e sai |
| `--quadros N` | sai depois de N quadros |
| `--medir` | imprime o custo de cada reconstrução de tela |
| `--completo` | pede os **17** botões do contrato (inclui L/R/L2/R2/home/cliques) |
| `--fisico` | lê o **hardware** em vez do contrato (imagem sem entrega de eventos) |

Ambiente: `GIOCHI_BUTTONS_MAP`, `TESTA_BOTOES_LOG`, `TESTA_BOTOES_INPUT`,
`TESTA_BOTOES_TAMANHO`, `GIOCHI_ROTATE`.

## Por que a engine 3D, e não `/dev/fb0`

Escrever no `/dev/fb0` tinha uma vantagem real — **não pede DRM master**, por isso
corria com o launcher a ocupar o KMSDRM. A desvantagem era não existir no PC, não
ter texto legível e obrigar a rodar bytes para o X55.

A engine resolve as três: a janela pede o **KMSDRM** quando não há
`SDL_VIDEODRIVER` (e cai para o driver do desktop se o DRM estiver ocupado, com
aviso), o texto é geometria ampliada sem filtragem, e a rotação é uma
transformação aplicada aos retângulos — o mesmo código que desenha no PC desenha
no console.

Consequência prática: num aparelho em que o launcher já tomou o DRM, o app
**não** consegue abrir a janela. Nesse caso corre-se sem o launcher (ou com
`SDL_VIDEODRIVER=kmsdrm` depois de ele sair) — a limitação é do KMSDRM, não do
app, e é a mesma dos jogos.

### Por que retângulos e não uma textura de fonte

Cada pixel aceso do glifo 5×7 vira um retângulo, agrupado **por cor** num único
`draw` (o shader tem uma cor por uniforme). Assim não há atlas, nem amostragem,
nem blur em escala grande; e como a geometria gira, o texto acompanha a rotação
do painel. O shader é o `Flat` embutido da engine: os vértices levam a normal na
direção da luz, o termo de Lambert vale `1.0` e a cor sai exactamente como foi
pedida — sem shader próprio no pacote.

## Qual nó lê: o contrato `Giochi Gamepad`

Desde 18/11/2026 o GIOCHI-SYSTEM publica **um** controle virtual chamado
`Giochi Gamepad`, com **17 botões** e **4 eixos**, que traduz o hardware de cada
placa. A ferramenta segue as três regras do guia
(`GIOCHI-SYSTEM/docs/entrada-para-equipes.md`):

1. **abre pelo nome**, nunca por índice — o `eventN` muda entre boots;
2. **uma fonte só** — evdev, nunca evdev + SDL somados;
3. **ignora o código que não conhece** — volume e power não são botões de
   gamepad e ficam de fora (o filtro é a faixa `BTN_*`).

```text
testa-botoes: a ler Giochi Gamepad
testa-botoes: Giochi Gamepad: 17 botao(oes) e 4 eixo(s)
04:39:15 pedia=A veio=A codigo=305 no=Giochi Gamepad | A esperado=305 obtido=305 OK
```

A linha `17 botao(oes) e 4 eixo(s)` sai das capacidades do nó no `sysfs`, e vai
também para o log:

```text
--- 00:34:14 contrato: Giochi Gamepad[17 btn, 4 eixo(s)]
```

Ela existe porque **nó presente não prova eventos a chegar**. Um log com
`contrato: …[17 btn, 4 eixo(s)]` e `apertados: nenhum` significa "o nó está
mudo", não "o botão está partido" — o `giochi-selftest` do sistema faz a mesma
distinção.

### Dois modos de sequência

| Modo | Botões | Quando usar |
| --- | --- | --- |
| padrão | **10** (A, B, X, Y, direcional, start, select) | a passada de todos os dias |
| `--completo` | **17** (soma L/R/L2/R2, home e os cliques dos analógicos) | conferir o contrato inteiro |

O contrato declara os 17 códigos **mesmo quando o plástico não tem o botão**
(`home`/`thumbl`/`thumbr` faltam em parte dos aparelhos). Num aparelho sem eles,
cada um custa três respostas erradas até a sequência seguir (`NAO CHEGOU`) — por
isso a passada rápida é o padrão, e o contrato inteiro é opt-in.

### Quando o contrato existe mas não entrega: `--fisico`

Há imagens em que o nó `Giochi Gamepad` existe, declara os 17 botões e **não
entrega eventos** — o caso das imagens anteriores a 18/11/2026, em que o daemon
do sistema não reencaminhava o `SYN_REPORT`. Medido nesta bancada em 18/11/2026:
os mesmos 20 eventos injetados via `uinput` chegaram ao virtual como **12
chaves e 1 sincronismo** numa tentativa, e como **0** na seguinte. Errático é
pior que mudo: parece botão avariado e não é.

Para medir nessa imagem existe `--fisico`, que lê os nós do hardware e ignora o
contrato:

```bash
giochi-testa-botoes --fisico
```

| | fonte | quando |
| --- | --- | --- |
| padrão | `Giochi Gamepad` | é o que o jogo vê; a regra do guia |
| `--fisico` | todos os `event*` exceto o contrato | contrato mudo, ou conferir o driver |

A escolha é **explícita** de propósito. Somar fontes foi o defeito do
`neon-drift` (um botão acendia acelerar e frear), e um fallback automático
esconderia o defeito do sistema em vez de o mostrar. A troca vai para o log:

```text
--- 00:37:08 fonte=fisica (--fisico: contrato ignorado de proposito)
```

Com `--fisico` a cadeia completa fecha no R35S: `FIM 10/10 ok, 0 erro(s)`.

### Por que a leitura não depende do `SYN_REPORT`

O `evdev` só publica um pacote ao cliente quando chega `EV_SYN/SYN_REPORT`. Esta
ferramenta decodifica cada registo de 24 bytes **individualmente**, então ela lê
o que chega mesmo de um nó que não fecha pacotes — o que a torna útil justamente
para diagnosticar esse defeito. Um app que espera o `SYN` (SDL, `libevdev`) não
vê nada no mesmo cenário.

## O que **não** faz## O que **não** faz

- Não é um jogo nem um teste automático: precisa de dedo (ou de um injetor
  uinput) para produzir eventos.
- Não mede latência nem repetição: mostra o estado, não o histórico.
- Não altera nada no aparelho.
- Não abre janela com o launcher a segurar o KMSDRM (ver acima).

## Para que serve

Entre "o kernel emite o código" e "o jogo reage" há duas coisas que falham
calado: o **nó** que o jogo abre, e o **nome** que o mapa dá a esse código. Esta
ferramenta mostra as duas na tela e regista as duas no log, sem SSH e sem
terminal.

Foi escrita depois do bug em que o `cobrinha` tinha `a` e `b` trocados: o
`/etc/giochi/buttons.map` declara `a = BTN_EAST (305)` e `b = BTN_SOUTH (304)`,
e o jogo assumia a convenção do SDL (`BTN_SOUTH` = A). Na tela, `A` e `305`
aparecem juntos — a divergência fica visível em vez de se adivinhar. O teste
`a_sequencia_segue_o_mapa_e_nao_a_convencao_do_sdl` prende essa regra.

## Estrutura

| Módulo | O que faz |
| --- | --- |
| `main.rs` | opções, janela, laço, e o fecho do log |
| `motor.rs` | desenha pela engine: um `draw` por cor, plano z=0, câmera do tamanho do painel |
| `desenho.rs` | o layout: mede, escala e posiciona; a marca que evita redesenhar |
| `tela.rs` | retângulos do quadro e conversão do espaço lógico para o físico |
| `fonte.rs` | a fonte 5×7 (dados) |
| `video.rs` | orientação do painel (a mesma regra dos jogos) |
| `entrada.rs` | leitura de `/dev/input/event*` e a troca para o contrato |
| `mapa.rs` | `/etc/giochi/buttons.map` |
| `sequencia.rs` | passos, veredicto e a lista de apertos |
| `registro.rs` | o log (append + `flush` por linha) |
| `sinais.rs` | `SIGTERM`/`SIGINT`/`SIGHUP` fecham o log |
| `bmp.rs` | `--quadro` (BMP de 32 bpp, sem dependências) |
| `vendor/` | cópia da engine 0.5.1 (ver abaixo) |

## Vendor

`vendor/` é uma **cópia** da engine, não um fork — regra R1 do `AGENTS.md`: o
repositório da engine é somente leitura.

```bash
git -C ../../GIOCHI-ENGINE-3D archive 107321c giochi-engine giochi-engine-3d \
  | tar -x -C vendor/
```

| | |
| --- | --- |
| commit copiado | `107321c` (GIOCHI-ENGINE-3D 0.5.1) |
| crates no snapshot | `giochi-engine`, `giochi-engine-3d` |
| alterações locais | **nenhuma** |
| `vendor/Cargo.toml` | escrito à mão: é o workspace da cópia (`rust-version`, versões, features) |

Nenhuma linha do código da engine foi alterada. Quando o `vendor/` for compilado
sozinho, use a feature do SDL do sistema (o CMake 4 recusa a `CMakeLists.txt`
antiga do SDL empacotado):

```bash
cargo build --manifest-path vendor/Cargo.toml --no-default-features --features sdl2-system
```

## Compilar

```bash
cargo test                                     # 78 testes, sem ecrã

export PKG_CONFIG_ALLOW_CROSS=1
export PKG_CONFIG_LIBDIR=$HOME/.cache/giochi-arm64/pkgconfig
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=$HOME/.cache/giochi-arm64/cc-aarch64.sh
export CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc
export RUSTFLAGS="-L $HOME/.cache/giochi-arm64/devlibs -L $HOME/.cache/giochi-arm64/sysroot/usr/aarch64-linux-gnu/lib"
cargo build --release --target aarch64-unknown-linux-gnu
aarch64-linux-gnu-strip target/aarch64-unknown-linux-gnu/release/giochi-testa-botoes
cp target/aarch64-unknown-linux-gnu/release/giochi-testa-botoes bin/
```

As dependências do binário têm de ser só estas:

```text
NEEDED  libSDL2-2.0.so.0
NEEDED  libgcc_s.so.1
NEEDED  libm.so.6
NEEDED  libc.so.6
```

## Instalar

Segue o padrão do sistema: `metadata.json` + `capa.png` + `bin/`.

```bash
# no PC, a partir do GIOCHI-APP (que tem o empacotador)
node scripts/empacotar.mjs <este-dir> --saida /tmp/pkg \
     --chave ~/.cache/giochi-system/chaves-loja/loja-privada.pem
bash scripts/aparelho.sh instalar-pacote /tmp/pkg/testa-botoes.giochi
bash scripts/aparelho.sh catalogo
```

O `kind: "app"` instala em `/user/apps/testa-botoes`, e o cartão aparece na aba
de apps do launcher.

## Medido no R35S com o contrato (18/11/2026)

Aparelho em bancada, `10.55.0.2`, imagem `main-334df9c` (`build-info.txt`),
daemon `/usr/bin/giochi-gamepad` **sem** a correção do `SYN_REPORT`.

| O que | Resultado |
| --- | --- |
| nó do contrato | `Giochi Gamepad`, `capabilities/key` com **17** bits, `abs` com **4**, `ev = 0xb` (`SYN`, `KEY`, `ABS`) |
| o que a ferramenta reporta | `Giochi Gamepad: 17 botao(oes) e 4 eixo(s)` |
| sequência com `--completo` | `passos=17` (o mapa do R35S declara os 17) |
| eventos injetados via `uinput` → daemon → virtual | **12 de 20** chaves e **1 de 20** `SYN` |
| a mesma sequência com `--fisico` (nó físico) | **10/10** (`FIM 10/10 ok, 0 erro(s)`) |
| repetição da medida no contrato | 0 eventos na tentativa seguinte — entrega errática |

A diferença entre as duas linhas de eventos é o defeito que o guia descreve: sem
`SYN_REPORT` o kernel não fecha o pacote no cliente, e o buffer transborda
perdendo eventos. **Não é defeito deste app** — a ferramenta lê o que o nó
entrega, e é ela que mostra o número. A correção é um rebuild da imagem (o
código do fix já está no `GIOCHI-SYSTEM`).

## Medido no PC (18/11/2026)

| Cenário | Resultado |
| --- | --- |
| sequência completa (10 eventos sintéticos) | `FIM 10/10 ok, 0 erro(s)` |
| sequência ao vivo (FIFO, 3 s, um evento por vez) | `FIM 10/10 ok, 0 erro(s)` e 20 reconstruções |
| erro de propósito (`B` onde se pedia `A`, 3×) | `A NAO CHEGOU apos 3 tentativas, seguindo` |
| `SIGTERM` a meio | `interrompido: 0/10 ok, 0 erro(s)` + `--- apertados: nenhum` |
| layout 640×480 / 1280×720 / 720×1280 | tudo dentro do painel, texto centrado (offsets ≤ 1 px) |
| `GIOCHI_ROTATE=270` em painel deitado | título no canto certo do buffer físico, texto girado |
| erro pintado na tela | 1 386 px na cor `#e05040` |

Os números de layout saem de ler o BMP do `--quadro` e medir a caixa de cada cor
— é o mesmo método dos jogos: número antes, número depois.
