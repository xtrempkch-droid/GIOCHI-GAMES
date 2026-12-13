# Regras de engenharia do Giochi, adotadas pelos jogos

> Resposta à issue **#6** deste repositório. O documento base, com as doze
> regras completas e a medição de cada uma, é
> [`docs/regras-para-outras-equipes.md`](https://github.com/xtrempkch-droid/GIOCHI-SYSTEM/blob/main/docs/regras-para-outras-equipes.md)
> do **GIOCHI-SYSTEM** (`71fa755`). Este arquivo é o **recorte dos quatro
> jogos**: o que cada um faz, onde está o código, e o que **não** foi testado.
>
> **Adotado em 13/12/2026**, no commit deste repositório que trouxe a guarda de
> rotação da #7 e o filtro de contrato da #2:
> `git log --oneline --grep 'rotação: o toolkit gira'`.
>
> Medições de aparelho citadas aqui, com procedência:
>
> | Aparelho | Imagem | Como foi conferido |
> | --- | --- | --- |
> | X55 | GIOCHI-SYSTEM `1263fc6` (`built_at_utc=2026-12-06T10:18:08Z`) | `/etc/giochi/build-info.txt` no aparelho; `strings /usr/lib/libSDL2-2.0.so.0 \| grep -c "panel orientation"` = 1 |
> | R35S | GIOCHI-SYSTEM `894f529` | painel 640×480 paisagem nativo; o patch de rotação do SDL2 é inerte aqui (`panel_rotation` = 0) |

## 1. Um mapa de botões só — e não é o do jogo

**Regra:** o jogo deriva a tabela do `buttons.map` (ou do controle virtual) e não
escreve a sua. Um segundo mapa diverge no dia em que o primeiro muda.

| Jogo | De onde vem o mapa | Onde |
| --- | --- | --- |
| `cobrinha` | `/etc/giochi/buttons.map`; tabela embutida só como reserva | `crates/ui-sdl/src/evdev.rs` (`MapaBotoes::carregar`) |
| `neon-drift` | idem, **mais** a tabela do contrato para o nó virtual | `crates/ui-sdl/src/evdev.rs` (`Mapa::do_sistema`/`padrao`) |
| `giochi-tower` | o `gamecontrollerdb.txt` da imagem, pelo `Input::gamepad` da engine | `vendor/giochi-engine/src/input/gamepad.rs` |
| `giochi-defender` | `/etc/giochi/buttons.map`, lido **por nome** (`nivel("a")`) | `src/input_evdev.rs` (`ButtonsMap::carregar`) |

Nenhum dos quatro fixa código de hardware para decidir ação. O que o
`neon-drift` fixa (`LESTE`=305, `SUL`=304) é a **direção física**, nomeada como
tal, e não "A" — a diferença está explicada no `README.md` dele.

## 2. Não somar fontes de input

**Regra:** uma fonte por execução. Somar dois caminhos com mapeamentos
diferentes acende ações contraditórias no mesmo quadro (o defeito medido na #1).

| Jogo | Como escolhe | Prova |
| --- | --- | --- |
| `neon-drift` | `entrada_jogo::dono` + `mascara_dos_botoes` (nunca `\|` das duas) | testes de `dono`/`mascara`; `--json` publica `botoes_de` = `evdev`/`sdl`/`nenhum` |
| `cobrinha` | o evdev é a fonte; o SDL não entra somando | `crates/ui-sdl/src/evdev.rs` (`escolher_fonte`) |
| `giochi-defender` | evdev **autoritativo**; o gamepad do SDL só responde quando o evdev não achou nada | `src/main.rs:1286` (`if controle.ativo()`) + teste `a_fonte_de_reserva_deriva_a_borda_do_nivel` |
| `giochi-tower` | o gamepad da engine; teclado/mouse são bancada | `src/engine_bridge/input.rs` |

## 3. O contrato: `Giochi Gamepad`, um nó, códigos fixos

**Regra:** com o controle virtual presente, ele é a **única** fonte. Ler os
`event*` todos entrega cada apertão duas vezes (e um mapa divergente entrega
duas ações).

| Jogo | Filtra pelo nome do contrato? | Onde |
| --- | --- | --- |
| `cobrinha` | **sim** — abre só o `Giochi Gamepad` quando existe | `evdev.rs::escolher_fonte` |
| `neon-drift` | **sim** — máscara separada para o contrato; física só na ausência dele | `evdev.rs::abrir_novos` + `entrada_jogo::dono` |
| `giochi-defender` | **sim** desde 13/12/2026 | `input_evdev.rs::escolher_fonte` + teste `o_contrato_e_a_unica_fonte_quando_existe` |
| `giochi-tower` | indireto: o SDL abre o contrato (`gamepad conectado: 'Giochi Gamepad'`) | medido no X55 |

Medido no X55 em 13/12/2026, com o daemon vivo:

```text
giochi-defender: controle: fonte é o contrato (`Giochi Gamepad`)
giochi-tower:    gamepad conectado: 'Giochi Gamepad' (joypad 1)
```

No `giochi-defender` a filtragem **não muda o comportamento de hoje** — o estado
é `código → nível`, e um evento repetido escreve o mesmo valor na mesma chave.
Ela entra pela regra (uma fonte só) e porque esse modelo de consumo só é imune
enquanto os dois mapas concordarem.

## 4. Medir no aparelho, e dizer a imagem

| Jogo | Aparelho | Número | Binário |
| --- | --- | --- | --- |
| `neon-drift` | R35S | **41,6 fps** numa corrida (cpu 12,0 ms, swap 11,4 ms) | 1 495 608 B, `v0.5.4` |
| `neon-drift` | X55 | 1280×720, `gl` Mali-G52 r1 (Panfrost), 50 desenhos no título | idem |
| `cobrinha` | X55 | 1280×720, projeto 1280×720, 75 fps de teto | 2 954 192 B, `v0.5.4` |
| `giochi-tower` | X55 | drawable 1280×720, 20/20 modelos | 2 116 688 B, `v0.5.4` |
| `giochi-defender` | X55 | 30 quadros, drawable 1280×720 | 1 837 832 B, `v0.5.4` |

Os números do R35S foram medidos com o binário de 03/12/2026; os do X55 em
13/12/2026, com a imagem `1263fc6`. **Nenhum dos quatro foi medido no X35H** —
o que o `giochi-defender` cita no README dele é de uma sessão anterior.

## 5. O que **não** foi testado (por jogo)

| Jogo | Aberto |
| --- | --- |
| `cobrinha` | overlay de diagnóstico só no `F1`, sem botão equivalente (R4); áudio não conferido no X55 |
| `neon-drift` | LAN entre dois **aparelhos** (só loopback no PC); X55 com o binário desta sessão não foi jogado a 60 fps — o teto medido é o do painel |
| `giochi-tower` | no aparelho só rodou por SSH com `config/`+`assets/` ao lado do binário; instalado pela **loja** não abre (falta o pacote `.giochi`, R2) |
| `giochi-defender` | X35H não repetido nesta sessão; volume de saída no X55 não medido |

## 6. Licença antes do recurso

Os quatro jogos são `license = "Proprietary"`. Nenhum embarca biblioteca
GPL/AGPL/LGPL no pacote: o `NEEDED` dos binários é `libSDL2*`, `libc`, `libm` e
`libgcc_s`.

## 7. A rotação é do toolkit (issue #7)

Esta regra nasceu **depois** do documento base, na imagem `1263fc6`: o
`libSDL2` lê a propriedade DRM `panel orientation` e apresenta o quadro girado,
entregando ao app uma janela **1280×720** num painel 720×1280.

**Regra:** nenhum jogo gira o próprio conteúdo enquanto roda por SDL2. A última
palavra é o formato da **janela** que o SDL entregou, não o que o arquivo
declara.

| Jogo | Antes (medido no X55) | Depois |
| --- | --- | --- |
| `neon-drift` | `painel 1280x720, rotação Ccw90 (sistema (fbcon/rotate))`, projeto **720×1280** dentro de 1280×720 | `rotação Nenhuma (janela paisagem (o toolkit girou))`, projeto 1280×720 |
| `cobrinha` | mesma cadeia (`video.rs` é cópia deliberada) | `painel 1280x720, projeto 1280x720, rotação Nenhuma (...)` |
| `giochi-tower` | aviso falso da engine: `WARN ... the picture will be turned` | `INFO ... the toolkit rotated the present and delivers a landscape mode` |
| `giochi-defender` | idem | idem |

Onde está a guarda: `crates/ui-sdl/src/video.rs::aplicar_guarda` (`cobrinha` e
`neon-drift`, cópias deliberadas) e `vendor/giochi-engine/src/platform/sdl.rs`
(`tower` e `defender` — adição local deste vendor, declarada nos três lugares do
§2 do `AGENTS.md`).

Consequência para o próximo jogo: **copiar o `ui-sdl` sem a guarda reintroduz o
defeito**, e o sintoma vai parecer regressão do sistema.
