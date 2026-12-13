# TRACK_SPECS — as cinco pistas, em números

> **Por que este arquivo existe.** Uma pista é **dado**, não código: o traçado é
> uma lista de pontos de controle com meia-largura por trecho, o relevo é um
> perfil `(fração, altura)` e as rampas são declaradas uma a uma
> (`crates/core/src/mapa.rs`). "É dado" sem número é fé — a pista pode
> comprimir, o relevo pode achatar e o nome do mapa continua o mesmo.
>
> Cada linha da tabela abaixo é **medida** pelo teste
> `as_fichas_dos_mapas_batem_com_o_documento`, em
> `crates/core/src/mapa.rs`. O teste falha quando a ficha e o mapa divergem, e é
> ele que impede este documento de envelhecer sozinho — o mesmo papel do
> `giochi-racer/tests/track_specs.rs` no repositório da engine.
>
> Nada aqui roda com janela: `Mapa::pista()` é geometria pura (amostra o traçado
> e mede comprimento, relevo, largura e obstáculos). É o que permite `cargo
> test` medir a pista sem GL.

## As cinco pistas

| Mapa | `id` | Volta | Desnível | Voltas | Tempo | Meia-largura | Rampas | Túneis | Obstáculos |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Avenida Central | `avenida` | 962,0 m | 0,0 m | 2 | 150 s | 8,0–19,0 m | 0 | 3 | 6 |
| Descida da Boavista | `boavista` | 1 309,3 m | 74,0 m | 2 | 185 s | 7,0–12,0 m | 0 | 2 | 6 |
| Circuito das Rampas | `circuito` | 2 081,1 m | 0,0 m | 2 | 260 s | 10,0–20,0 m | 3 | 0 | 6 |
| Porto Noturno | `porto` | 1 192,7 m | 0,0 m | 3 | 210 s | 9,0–19,0 m | 0 | 0 | 6 |
| Salar | `salar` | 2 188,4 m | 0,0 m | 2 | 230 s | 14,0–16,0 m | 1 | 0 | 6 |

`Avenida Central` é a pista de referência: é ela que o `--mapa` ausente escolhe
(`mapa::PADRAO`), e é contra o comprimento dela que o "dobro" do Circuito é
medido.

## O que cada número promete

| Coluna | De onde sai | O que quebra se mudar |
| --- | --- | --- |
| Volta | `Pista::comprimento()` — a polilinha fechada amostrada | o "dobro da avenida" do Circuito (teste `o_circuito_tem_o_dobro_do_tamanho_da_avenida`) |
| Desnível | `Mapa::desnivel()` — máximo menos mínimo do perfil | a Boavista deixa de ser descida, e o teste do salto perde a rampa natural |
| Voltas | `Mapa::voltas` | a contagem de volta e o tempo limite; o Porto é o único de 3 |
| Tempo | `Mapa::tempo_limite` | o `Desfecho::TempoEsgotado` passa a ser o desfecho normal |
| Meia-largura | mínimo e máximo de `Mapa::larguras` | a IA usa a largura do trecho para escolher a linha; estreitar sem querer põe a IA na relva |
| Rampas | `Pista::rampas()` | o salto existe, mas o carro não decola (ou decola em toda curva) |
| Túneis | `Mapa::tuneis` | o trecho vira céu aberto, e a malha do teto some |
| Obstáculos | `Pista::obstaculos()` | o raspão e a batida deixam de ter pontos no traçado |

## Por que não `.scene` do editor

O formato de cena do editor (`docs/3D.md §6` da engine) é a **fonte** para um
jogo que é editado no editor. O Neon Drift não é: as pistas nasceram de
constantes medidas e são verificadas por teste a cada `cargo test`, o que dá o
mesmo contrato (dado revisível, com número) sem acoplar o jogo ao formato de
outra ferramenta. Migrar agora custaria reescrever cinco pistas e o gerador de
malhas, sem mudar um pixel nem um número da tabela acima — e o §4 da R3 diz que
o esforço vai primeiro onde há defeito.

Se um dia as pistas forem editadas em ferramenta, o caminho é o inverso: gerar
`mapa.rs` a partir de `.scene` por script e manter **este** teste medindo o
resultado — o arquivo editável não substitui a medição.
