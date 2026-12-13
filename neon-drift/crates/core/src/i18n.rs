//! Catálogo de texto da interface.
//!
//! ## Por que um catálogo, e não literais espalhados
//!
//! Até a 1.0.1 todo rótulo de tela era um literal no ponto de desenho — `"MAPA"`
//! no menu, `"VOLTA"` no HUD, `"VITORIA"` no resultado. Isso custa duas coisas
//! que só aparecem quando se traduz o jogo:
//!
//! * não há **lista** do que existe para traduzir: a única forma de achar os
//!   textos é varrer o desenho, e o que ficar de fora some em silêncio;
//! * uma língua nova é um `if` no meio do quadro, e o layout que mediu o
//!   português passa a medir outra coisa sem que ninguém note.
//!
//! Aqui o texto é **dado**: cada [`Chave`] tem uma linha nas duas línguas, e
//! [`Chave::TODAS`] permite que um teste exija que não falte nenhuma. O desenho
//! só chama [`texto`], e não decide idioma nem formata.
//!
//! ## O que **não** entra no catálogo
//!
//! * Nomes próprios: `NEON DRIFT`, os mapas (`Avenida Central`), os pilotos da
//!   IA (`VULTO`, `BRASA`, `TURBO`). Trocar "Avenida Central" por "Central
//!   Avenue" seria reescrever a pista, não traduzir a tela.
//! * Vocabulário de máquina: as unidades (`KM/H`, `NITRO`, `DRIFT`) e o resumo
//!   de rede (`LAN HOST … CLIENTES … SNAP 15HZ`). Os primeiros são iguais nas
//!   duas línguas; o segundo é o contrato que o README cita literalmente, e
//!   traduzi-lo quebraria a comparação com o log.
//!
//! ## Como o idioma é escolhido
//!
//! `GIOCHI_IDIOMA` (ambiente) ou `--idioma` (linha de comando): `pt`, `pt-br`,
//! `en`, `en-us`. Valor desconhecido **não** derruba o jogo — cai no padrão e
//! quem chamou pode avisar. Num handheld não há terminal para reler o erro.

#![forbid(unsafe_code)]

use crate::fonte;

/// Idioma da interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Idioma {
    /// Português do Brasil — o padrão, e a língua em que o jogo foi escrito.
    #[default]
    PtBr,
    /// Inglês.
    En,
}

impl Idioma {
    /// Código estável, para o `--json` e para o log.
    pub fn codigo(self) -> &'static str {
        match self {
            Idioma::PtBr => "pt-br",
            Idioma::En => "en",
        }
    }

    /// Interpreta `pt`, `pt-br`, `en`, `en-us` (sem diferenciar maiúsculas).
    ///
    /// Devolve `None` para qualquer outra coisa: quem lê do ambiente decide o
    /// que fazer com um valor inválido, e a decisão não pode ser "obedecer".
    pub fn de_codigo(valor: &str) -> Option<Self> {
        let normalizado = valor.trim().to_ascii_lowercase().replace('_', "-");
        match normalizado.as_str() {
            "pt" | "pt-br" | "pt-br-br" | "br" | "portugues" | "português" => Some(Idioma::PtBr),
            "en" | "en-us" | "en-gb" | "english" | "ingles" | "inglês" => Some(Idioma::En),
            _ => None,
        }
    }

    /// Idioma de `GIOCHI_IDIOMA`, com o padrão quando ausente ou inválido.
    pub fn do_ambiente() -> Self {
        std::env::var("GIOCHI_IDIOMA")
            .ok()
            .and_then(|valor| Idioma::de_codigo(&valor))
            .unwrap_or_default()
    }
}

/// Uma chave do catálogo.
///
/// A variante existe para que o compilador cobre quem esqueceu de listar a
/// tradução: [`Chave::TODAS`] é a lista, e o teste de completude compara as duas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chave {
    /// Rótulo da linha de mapa.
    MenuMapa,
    /// Rótulo da linha de dificuldade.
    MenuDificuldade,
    /// Rótulo da linha de escala de renderização.
    MenuQualidade,
    /// Rótulo da linha do overlay de desempenho.
    MenuPerfil,
    /// Rótulo da linha da LAN.
    MenuLan,
    /// Rótulo da linha de começar.
    MenuJogar,
    /// Valor de interruptor ligado.
    ValorLigado,
    /// Valor de interruptor desligado.
    ValorDesligado,
    /// Dica da linha de mapa.
    DicaMapa,
    /// Dica da linha de escala.
    DicaQualidade,
    /// Dica da linha do overlay.
    DicaPerfil,
    /// Dica da linha de LAN, quando ela está desligada.
    DicaLanEscolhe,
    /// Dica da linha de LAN, quando ela está no ar.
    DicaLanDesliga,
    /// Dica da linha de começar.
    DicaJogar,
    /// Estado de LAN desligada (texto de tela; o `--json` usa `AcaoLan::rotulo`).
    LanDesligada,
    /// Ação de hospedar (texto de tela).
    LanHospedar,
    /// Ação de entrar por mDNS (texto de tela).
    LanEntrar,
    /// Prefixo do contador de voltas do HUD.
    HudVolta,
    /// Prefixo da posição de corrida do HUD.
    HudPos,
    /// Subtítulo da tela de título.
    TituloSubtitulo,
    /// Primeira linha da legenda de controles.
    ControlesLinha1,
    /// Segunda linha da legenda de controles.
    ControlesLinha2,
    /// Terceira linha da legenda de controles.
    ControlesLinha3,
    /// Dica de reiniciar no resultado.
    ResultadoReiniciar,
    /// Dica de voltar ao menu no resultado.
    ResultadoMenu,
    /// Rótulo da posição final no resultado.
    ResultadoPosicao,
    /// Rótulo do tempo final no resultado.
    ResultadoTempo,
    /// Título de vitória.
    DesfechoVitoria,
    /// Título de derrota.
    DesfechoDerrota,
    /// Título de tempo esgotado.
    DesfechoTempo,
    /// Título de "acabou" sem resultado (corrida ainda em andamento).
    DesfechoFim,
    /// Nome da dificuldade fácil.
    DifFacil,
    /// Explicação da dificuldade fácil.
    DifFacilDica,
    /// Nome da dificuldade normal.
    DifNormal,
    /// Explicação da dificuldade normal.
    DifNormalDica,
    /// Nome da dificuldade difícil.
    DifDificil,
    /// Explicação da dificuldade difícil.
    DifDificilDica,
    /// Nome da dificuldade desafiante.
    DifDesafiante,
    /// Explicação da dificuldade desafiante.
    DifDesafianteDica,
}

impl Chave {
    /// Toda chave do catálogo, na ordem em que aparece na tela.
    ///
    /// É a lista que o teste de completude percorre: uma variante nova sem
    /// tradução faz `cargo test` falhar em vez de mostrar a chave crua.
    pub const TODAS: [Chave; 39] = [
        Chave::MenuMapa,
        Chave::MenuDificuldade,
        Chave::MenuQualidade,
        Chave::MenuPerfil,
        Chave::MenuLan,
        Chave::MenuJogar,
        Chave::ValorLigado,
        Chave::ValorDesligado,
        Chave::DicaMapa,
        Chave::DicaQualidade,
        Chave::DicaPerfil,
        Chave::DicaLanEscolhe,
        Chave::DicaLanDesliga,
        Chave::DicaJogar,
        Chave::LanDesligada,
        Chave::LanHospedar,
        Chave::LanEntrar,
        Chave::HudVolta,
        Chave::HudPos,
        Chave::TituloSubtitulo,
        Chave::ControlesLinha1,
        Chave::ControlesLinha2,
        Chave::ControlesLinha3,
        Chave::ResultadoReiniciar,
        Chave::ResultadoMenu,
        Chave::ResultadoPosicao,
        Chave::ResultadoTempo,
        Chave::DesfechoVitoria,
        Chave::DesfechoDerrota,
        Chave::DesfechoTempo,
        Chave::DesfechoFim,
        Chave::DifFacil,
        Chave::DifFacilDica,
        Chave::DifNormal,
        Chave::DifNormalDica,
        Chave::DifDificil,
        Chave::DifDificilDica,
        Chave::DifDesafiante,
        Chave::DifDesafianteDica,
    ];
}

/// Uma linha do catálogo: chave, português e inglês.
pub type Linha = (Chave, &'static str, &'static str);

/// O catálogo inteiro.
///
/// O texto é guardado na caixa em que é escrito — rótulo de menu em caixa alta,
/// explicação de dificuldade em minúscula, como no `eprintln` de diagnóstico.
/// Quem desenha normaliza com [`fonte::para_ascii`], e é essa a forma que o
/// teste `todas_as_traducoes_desenham` confere: um caractere sem glifo vira um
/// buraco no meio da palavra ("RITMO DE FBRICA").
pub const CATALOGO: [Linha; 39] = [
    (Chave::MenuMapa, "MAPA", "TRACK"),
    (Chave::MenuDificuldade, "DIFICULDADE", "DIFFICULTY"),
    (Chave::MenuQualidade, "QUALIDADE", "QUALITY"),
    (Chave::MenuPerfil, "PERFIL", "PROFILE"),
    (Chave::MenuLan, "LAN", "LAN"),
    (Chave::MenuJogar, "JOGAR", "PLAY"),
    (Chave::ValorLigado, "LIGADO", "ON"),
    (Chave::ValorDesligado, "DESLIGADO", "OFF"),
    (Chave::DicaMapa, "ESQ/DIR TROCA O MAPA", "LEFT/RIGHT CHANGES THE TRACK"),
    (
        Chave::DicaQualidade,
        "ESQ/DIR MUDA A RESOLUCAO INTERNA",
        "LEFT/RIGHT CHANGES THE RENDER SCALE",
    ),
    (
        Chave::DicaPerfil,
        "ESQ/DIR OU A LIGA O OVERLAY",
        "LEFT/RIGHT OR A TOGGLES THE OVERLAY",
    ),
    (
        Chave::DicaLanEscolhe,
        "ESQ/DIR ESCOLHE   A EXECUTA",
        "LEFT/RIGHT PICKS   A RUNS",
    ),
    (Chave::DicaLanDesliga, "A DESLIGA A LAN", "A TURNS THE LAN OFF"),
    (
        Chave::DicaJogar,
        "A OU START COMECAM A CORRIDA",
        "A OR START BEGINS THE RACE",
    ),
    // Caixa alta porque este é o **texto de tela**: `AcaoLan::rotulo` continua
    // minúsculo, e é o valor de máquina do `--json`.
    (Chave::LanDesligada, "DESLIGADA", "OFF"),
    (Chave::LanHospedar, "HOSPEDAR", "HOST"),
    (Chave::LanEntrar, "ENTRAR POR MDNS", "JOIN BY MDNS"),
    (Chave::HudVolta, "VOLTA", "LAP"),
    (Chave::HudPos, "POS", "POS"),
    (
        Chave::TituloSubtitulo,
        "CORRIDA NOTURNA ARCADE",
        "ARCADE NIGHT RACE",
    ),
    (
        Chave::ControlesLinha1,
        "ANALOGICO/DIRECIONAL VIRAR   A OU GATILHO ACELERAR",
        "STICK/D-PAD STEER   A OR TRIGGER ACCELERATE",
    ),
    (
        Chave::ControlesLinha2,
        "B OU GATILHO FREAR   L1/R1 DERRAPAR   L2/R2 NITRO",
        "B OR TRIGGER BRAKE   L1/R1 DRIFT   L2/R2 NITRO",
    ),
    (
        Chave::ControlesLinha3,
        "X OVERLAY   START JOGAR   Y VOLTAR",
        "X OVERLAY   START PLAY   Y BACK",
    ),
    (
        Chave::ResultadoReiniciar,
        "A OU START  REINICIAR",
        "A OR START  RESTART",
    ),
    (Chave::ResultadoMenu, "Y  VOLTAR AO MENU", "Y  BACK TO MENU"),
    (Chave::ResultadoPosicao, "POSICAO", "POSITION"),
    (Chave::ResultadoTempo, "TEMPO", "TIME"),
    (Chave::DesfechoVitoria, "VITORIA", "WIN"),
    (Chave::DesfechoDerrota, "DERROTA", "DEFEAT"),
    (Chave::DesfechoTempo, "TEMPO ESGOTADO", "TIME UP"),
    (Chave::DesfechoFim, "FIM", "END"),
    (Chave::DifFacil, "FACIL", "EASY"),
    (
        Chave::DifFacilDica,
        "adversarios 12% mais lentos",
        "rivals 12% slower",
    ),
    (Chave::DifNormal, "NORMAL", "NORMAL"),
    (Chave::DifNormalDica, "a corrida balanceada", "the balanced race"),
    (Chave::DifDificil, "DIFICIL", "HARD"),
    (
        Chave::DifDificilDica,
        "adversarios 8% mais rapidos",
        "rivals 8% faster",
    ),
    (Chave::DifDesafiante, "DESAFIANTE", "CHALLENGER"),
    (
        Chave::DifDesafianteDica,
        "adversarios 10% mais rapidos e voce 5% mais lento",
        "rivals 10% faster and you 5% slower",
    ),
];

/// O texto de `chave` em `idioma`.
///
/// Nunca devolve a chave crua nem uma string vazia: uma linha ausente do
/// catálogo é erro de programação, e o teste de completude é quem o pega.
///
/// # Panics
///
/// Se `chave` não estiver em [`CATALOGO`]. Isso não pode acontecer com o
/// catálogo coerente; o `expect` está aqui para que a quebra aconteça no teste,
/// não como texto errado no painel do jogador.
pub fn texto(idioma: Idioma, chave: Chave) -> &'static str {
    let linha = CATALOGO
        .iter()
        .find(|(c, _, _)| *c == chave)
        .expect("toda Chave tem uma linha no CATALOGO");
    match idioma {
        Idioma::PtBr => linha.1,
        Idioma::En => linha.2,
    }
}

/// `texto` já passado por [`fonte::para_ascii`], para desenhar direto.
///
/// Existe porque a fonte não tem acento: quem chama `texto` para desenhar
/// precisa da conversão, e esquecê-la produz o buraco no meio da palavra.
pub fn texto_ascii(idioma: Idioma, chave: Chave) -> String {
    fonte::para_ascii(texto(idioma, chave))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn toda_chave_tem_linha_no_catalogo() {
        for chave in Chave::TODAS {
            assert!(
                CATALOGO.iter().any(|(c, _, _)| *c == chave),
                "a chave {chave:?} não tem linha no catálogo"
            );
        }
    }

    #[test]
    fn o_catalogo_nao_repete_chave() {
        // A tabela é a fonte do texto; duas linhas para a mesma chave significam
        // que uma delas nunca é lida, e a que vale depende da ordem — que é
        // exatamente o tipo de "funciona até alguém reordenar" que este teste
        // elimina.
        for (i, (chave, _, _)) in CATALOGO.iter().enumerate() {
            for (outra, _, _) in CATALOGO.iter().skip(i + 1) {
                assert_ne!(chave, outra, "chave {chave:?} aparece duas vezes");
            }
        }
    }

    #[test]
    fn nenhuma_traducao_e_vazia() {
        for (chave, pt, en) in CATALOGO {
            assert!(!pt.trim().is_empty(), "{chave:?} sem português");
            assert!(!en.trim().is_empty(), "{chave:?} sem inglês");
        }
    }

    #[test]
    fn todas_as_traducoes_desenham() {
        // A fonte do HUD é 5×7 maiúscula; um caractere sem glifo vira um buraco
        // no meio da palavra ("RITMO DE FBRICA"). Este teste é o que impede uma
        // tradução nova de chegar ao painel com `’` ou `ç`.
        for idioma in [Idioma::PtBr, Idioma::En] {
            for chave in Chave::TODAS {
                // A mesma normalização do desenho (`cena3d` → `para_ascii`).
                for c in fonte::para_ascii(texto(idioma, chave)).chars() {
                    assert!(
                        fonte::glifo(c).is_some(),
                        "{} de {chave:?} tem {c:?}, que a fonte não desenha",
                        idioma.codigo()
                    );
                }
            }
        }
    }

    #[test]
    fn os_dois_idiomas_diferem_onde_deve() {
        // Uma tradução copiada do português é fácil de não notar: "JOGAR" numa
        // tela inglesa lê como erro de digitação. Onde a palavra muda de fato,
        // o inglês tem de ser outro texto.
        for chave in [
            Chave::MenuMapa,
            Chave::MenuJogar,
            Chave::ValorDesligado,
            Chave::HudVolta,
            Chave::DesfechoVitoria,
        ] {
            assert_ne!(
                texto(Idioma::PtBr, chave),
                texto(Idioma::En, chave),
                "{chave:?} tem o mesmo texto nas duas línguas"
            );
        }
    }

    #[test]
    fn codigos_de_idioma_sao_interpretados() {
        assert_eq!(Idioma::de_codigo("pt"), Some(Idioma::PtBr));
        assert_eq!(Idioma::de_codigo("PT-BR"), Some(Idioma::PtBr));
        assert_eq!(Idioma::de_codigo(" en_us "), Some(Idioma::En));
        assert_eq!(Idioma::de_codigo("en"), Some(Idioma::En));
        // Desconhecido não é "o padrão": é `None`, quem chamou decide.
        assert_eq!(Idioma::de_codigo("klingon"), None);
        assert_eq!(Idioma::de_codigo(""), None);
    }

    #[test]
    fn o_padrao_e_o_portugues() {
        // O jogo foi escrito em português e o README cita os rótulos; trocar o
        // padrão mudaria a tela de quem nunca pediu outra língua.
        assert_eq!(Idioma::default(), Idioma::PtBr);
    }
}
