//! Tradução de botão em intenção.
//!
//! O código evdev cru e o código de tecla chegam de fontes diferentes (a thread
//! de `/dev/input` e o SDL), mas o jogo só conhece `Acao`. Isso mantém o núcleo
//! sem dependência de plataforma e faz o mapeamento ser uma tabela testável.

use crate::jogo::Direcao;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acao {
    Dir(Direcao),
    /// Começar, ou recomeçar depois de perder.
    Confirmar,
    Sair,
}

/// Códigos evdev canónicos do contrato `Giochi Gamepad`.
///
/// O direcional está na faixa `BTN_DPAD_*` (544-547), não em `KEY_*`.
///
/// **`BTN_EAST` é o `a` e `BTN_SOUTH` é o `b`**, e não o contrário. É o que o
/// `/etc/giochi/buttons.map` do GIOCHI-SYSTEM declara nos três aparelhos
/// (`a = BTN_EAST`, `b = BTN_SOUTH`), e o controle virtual espelha esse layout
/// sem traduzir. Assumir a convenção do SDL (`BTN_SOUTH` = A) invertia os dois
/// no aparelho: medido no R35S em 17/11/2026, apertar **A** saía do jogo e
/// apertar **B** começava a partida.
pub mod evdev {
    pub const DPAD_UP: u16 = 544;
    pub const DPAD_DOWN: u16 = 545;
    pub const DPAD_LEFT: u16 = 546;
    pub const DPAD_RIGHT: u16 = 547;

    pub const SOUTH: u16 = 304;
    pub const EAST: u16 = 305;
    pub const NORTH: u16 = 307;
    pub const WEST: u16 = 308;
    pub const TL: u16 = 310;
    pub const TR: u16 = 311;
    pub const TL2: u16 = 312;
    pub const TR2: u16 = 313;
    pub const SELECT: u16 = 314;
    pub const START: u16 = 315;
    pub const MODE: u16 = 316;
    pub const THUMBL: u16 = 317;
    pub const THUMBR: u16 = 318;
}

/// Nome do ficheiro que declara o mapa semântico de cada aparelho.
pub const MAPA_PADRAO: &str = "/etc/giochi/buttons.map";

/// Variável que aponta para outro mapa (testes, bancada, aparelho novo).
pub const MAPA_ENV: &str = "GIOCHI_BUTTONS_MAP";

/// Códigos evdev que cada intenção usa **neste aparelho**.
///
/// O jogo não adivinha: lê o `buttons.map` que o sistema publica, onde `a` e `b`
/// são nomes e o código é consequência do hardware. Um aparelho novo entra
/// editando o mapa lá, sem tocar aqui.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapaBotoes {
    pub cima: u16,
    pub baixo: u16,
    pub esquerda: u16,
    pub direita: u16,
    /// `a` — botão de confirmar.
    pub confirmar: u16,
    /// `start` — também confirma, e é o segundo caminho de quem só quer correr.
    pub confirmar_alt: u16,
    /// `b` — botão de sair.
    pub sair: u16,
    /// `select` — também sai.
    pub sair_alt: u16,
}

impl Default for MapaBotoes {
    fn default() -> Self {
        Self {
            cima: evdev::DPAD_UP,
            baixo: evdev::DPAD_DOWN,
            esquerda: evdev::DPAD_LEFT,
            direita: evdev::DPAD_RIGHT,
            confirmar: evdev::EAST,
            confirmar_alt: evdev::START,
            sair: evdev::SOUTH,
            sair_alt: evdev::SELECT,
        }
    }
}

impl MapaBotoes {
    /// Lê o mapa do sistema; sem ficheiro legível, fica o canónico.
    ///
    /// Devolve também o caminho **quando foi lido**: sem isso, "a tecla A sai do
    /// jogo" não distingue mapa errado de mapa ausente — e é o diagnóstico que
    /// faltou quando o `a`/`b` saíram trocados no aparelho.
    pub fn carregar() -> (Self, Option<std::path::PathBuf>) {
        let caminho = std::env::var(MAPA_ENV).unwrap_or_else(|_| MAPA_PADRAO.to_string());
        match std::fs::read_to_string(&caminho) {
            Ok(texto) => (Self::de_texto(&texto), Some(std::path::PathBuf::from(caminho))),
            Err(_) => (Self::default(), None),
        }
    }

    /// Interpreta o formato do `buttons.map`: `nome = SIMBOLO  # comentário`.
    ///
    /// Linhas desconhecidas ou com símbolo fora da tabela **mantêm o canónico**,
    /// em vez de deixar o botão sem função: um mapa pela metade não pode
    /// desligar o controle.
    pub fn de_texto(texto: &str) -> Self {
        let mut mapa = Self::default();
        for linha in texto.lines() {
            let linha = linha.split('#').next().unwrap_or("");
            let Some((nome, simbolo)) = linha.split_once('=') else {
                continue;
            };
            let (nome, simbolo) = (nome.trim(), simbolo.trim());
            let Some(codigo) = codigo_do_simbolo(simbolo) else {
                continue;
            };
            match nome {
                "up" => mapa.cima = codigo,
                "down" => mapa.baixo = codigo,
                "left" => mapa.esquerda = codigo,
                "right" => mapa.direita = codigo,
                "a" => mapa.confirmar = codigo,
                "start" => mapa.confirmar_alt = codigo,
                "b" => mapa.sair = codigo,
                "select" => mapa.sair_alt = codigo,
                _ => {}
            }
        }
        mapa
    }

    /// Converte código evdev em ação. `None` = botão que o jogo ignora.
    pub fn acao(&self, codigo: u16) -> Option<Acao> {
        match codigo {
            c if c == self.cima => Some(Acao::Dir(Direcao::Cima)),
            c if c == self.baixo => Some(Acao::Dir(Direcao::Baixo)),
            c if c == self.esquerda => Some(Acao::Dir(Direcao::Esquerda)),
            c if c == self.direita => Some(Acao::Dir(Direcao::Direita)),
            c if c == self.confirmar || c == self.confirmar_alt => Some(Acao::Confirmar),
            c if c == self.sair || c == self.sair_alt => Some(Acao::Sair),
            _ => None,
        }
    }
}

/// `BTN_*`/`KEY_*` do `buttons.map` → código evdev.
///
/// Só os símbolos que um controle de console declara. O que não está aqui é
/// ignorado pelo `de_texto`, e o mapa mantém o canónico para esse botão.
fn codigo_do_simbolo(simbolo: &str) -> Option<u16> {
    Some(match simbolo {
        "BTN_SOUTH" | "BTN_A" => evdev::SOUTH,
        "BTN_EAST" | "BTN_B" => evdev::EAST,
        "BTN_NORTH" | "BTN_X" => evdev::NORTH,
        "BTN_WEST" | "BTN_Y" => evdev::WEST,
        "BTN_TL" => evdev::TL,
        "BTN_TR" => evdev::TR,
        "BTN_TL2" => evdev::TL2,
        "BTN_TR2" => evdev::TR2,
        "BTN_SELECT" => evdev::SELECT,
        "BTN_START" => evdev::START,
        "BTN_MODE" => evdev::MODE,
        "BTN_THUMBL" => evdev::THUMBL,
        "BTN_THUMBR" => evdev::THUMBR,
        "BTN_DPAD_UP" => evdev::DPAD_UP,
        "BTN_DPAD_DOWN" => evdev::DPAD_DOWN,
        "BTN_DPAD_LEFT" => evdev::DPAD_LEFT,
        "BTN_DPAD_RIGHT" => evdev::DPAD_RIGHT,
        // Alguns aparelhos declaram o direcional como teclas.
        "KEY_UP" => 103,
        "KEY_DOWN" => 108,
        "KEY_LEFT" => 105,
        "KEY_RIGHT" => 106,
        "KEY_ENTER" => 28,
        "KEY_ESC" => 1,
        _ => return None,
    })
}

/// Converte código evdev em ação **com o mapa canónico**.
///
/// Atalho para quem não tem um [`MapaBotoes`] à mão; o binário usa
/// [`MapaBotoes::carregar`], que respeita o `/etc/giochi/buttons.map`.
pub fn de_evdev(codigo: u16) -> Option<Acao> {
    MapaBotoes::default().acao(codigo)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_direcional_vira_direcao() {
        assert_eq!(de_evdev(544), Some(Acao::Dir(Direcao::Cima)));
        assert_eq!(de_evdev(547), Some(Acao::Dir(Direcao::Direita)));
    }

    #[test]
    fn o_canonico_segue_o_mapa_do_sistema() {
        // Medido no R35S em 17/11/2026, com o binário anterior:
        //   `a = BTN_EAST`  (305) e `b = BTN_SOUTH` (304)
        // O jogo assumia o contrário (convenção do SDL), então apertar **A**
        // saía da partida e apertar **B** começava. Este teste prende o mapa.
        let m = MapaBotoes::default();
        assert_eq!(m.acao(305), Some(Acao::Confirmar), "BTN_EAST é o a");
        assert_eq!(m.acao(304), Some(Acao::Sair), "BTN_SOUTH é o b");
    }

    #[test]
    fn o_mapa_do_aparelho_manda_sobre_o_canonico() {
        // Formato real do `/etc/giochi/buttons.map` do R35S.
        let texto = "\
a       = BTN_EAST         # GPIO KEY BTN-A
b       = BTN_SOUTH        # GPIO BTN-B
x       = BTN_NORTH        # GPIO BTN-X
y       = BTN_WEST         # GPIO BTN-Y
start   = BTN_START        # GPIO BTN_START
select  = BTN_SELECT       # GPIO BTN_SELECT
up      = BTN_DPAD_UP
down    = BTN_DPAD_DOWN
left    = BTN_DPAD_LEFT
right   = BTN_DPAD_RIGHT
";
        let m = MapaBotoes::de_texto(texto);
        assert_eq!(m.acao(305), Some(Acao::Confirmar));
        assert_eq!(m.acao(304), Some(Acao::Sair));
        assert_eq!(m.acao(315), Some(Acao::Confirmar), "start também confirma");
        assert_eq!(m.acao(314), Some(Acao::Sair), "select também sai");
        assert_eq!(m.acao(544), Some(Acao::Dir(Direcao::Cima)));
        assert_eq!(m.acao(547), Some(Acao::Dir(Direcao::Direita)));
    }

    #[test]
    fn um_aparelho_com_a_e_b_trocados_e_respeitado() {
        // O ponto do mapa é este: quem manda é o ficheiro, não a convenção do
        // código. Um aparelho que declare o contrário continua jogável.
        let m = MapaBotoes::de_texto("a = BTN_SOUTH\nb = BTN_EAST\n");
        assert_eq!(m.acao(304), Some(Acao::Confirmar));
        assert_eq!(m.acao(305), Some(Acao::Sair));
    }

    #[test]
    fn linha_estranha_nao_desliga_o_botao() {
        // Mapa pela metade não pode deixar o controle sem função: o que não
        // resolve mantém o canónico, e o que é lixo é ignorado.
        let m = MapaBotoes::de_texto("a = BTN_INVENTADO\nisto nao e mapa\nb = \n");
        assert_eq!(m, MapaBotoes::default());
        assert_eq!(m.acao(305), Some(Acao::Confirmar));
    }

    #[test]
    fn mapa_vazio_fica_canonico() {
        assert_eq!(MapaBotoes::de_texto(""), MapaBotoes::default());
    }

    #[test]
    fn codigo_desconhecido_nao_vira_acao() {
        // O kernel declara 116 (KEY_POWER) no X55 e não no R35S. Um botão que o
        // jogo não conhece não pode virar `Confirmar` por acidente.
        assert_eq!(de_evdev(116), None);
        assert_eq!(de_evdev(0), None);
    }

    #[test]
    fn volume_nao_controla_o_jogo() {
        assert_eq!(de_evdev(114), None);
        assert_eq!(de_evdev(115), None);
    }
}
