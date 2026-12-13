//! O contrato de botões do sistema (`/etc/giochi/buttons.map`).
//!
//! É a parte que liga a ferramenta ao contrato: `305` vira `A` porque o mapa diz
//! `a = BTN_EAST`. Sem isso a tela mostraria só números, e a divergência que
//! quebrou o `cobrinha` (`a`/`b` trocados) continuaria invisível.

use std::collections::BTreeMap;

/// Caminho que o GIOCHI-SYSTEM instala; `GIOCHI_BUTTONS_MAP` permite outro.
pub const CAMINHO_PADRAO: &str = "/etc/giochi/buttons.map";

/// Nome simbólico do código, para a tela não mostrar só um número.
pub fn nome_do_codigo(codigo: u16) -> &'static str {
    match codigo {
        304 => "BTN_SOUTH",
        305 => "BTN_EAST",
        307 => "BTN_NORTH",
        308 => "BTN_WEST",
        310 => "BTN_TL",
        311 => "BTN_TR",
        312 => "BTN_TL2",
        313 => "BTN_TR2",
        314 => "BTN_SELECT",
        315 => "BTN_START",
        316 => "BTN_MODE",
        317 => "BTN_THUMBL",
        318 => "BTN_THUMBR",
        544 => "BTN_DPAD_UP",
        545 => "BTN_DPAD_DOWN",
        546 => "BTN_DPAD_LEFT",
        547 => "BTN_DPAD_RIGHT",
        _ => "",
    }
}

/// Código evdev de um símbolo do mapa.
pub fn codigo_do_simbolo(simbolo: &str) -> Option<u16> {
    Some(match simbolo {
        "BTN_SOUTH" | "BTN_A" => 304,
        "BTN_EAST" | "BTN_B" => 305,
        "BTN_NORTH" | "BTN_X" => 307,
        "BTN_WEST" | "BTN_Y" => 308,
        "BTN_TL" => 310,
        "BTN_TR" => 311,
        "BTN_TL2" => 312,
        "BTN_TR2" => 313,
        "BTN_SELECT" => 314,
        "BTN_START" => 315,
        "BTN_MODE" => 316,
        "BTN_THUMBL" => 317,
        "BTN_THUMBR" => 318,
        "BTN_DPAD_UP" => 544,
        "BTN_DPAD_DOWN" => 545,
        "BTN_DPAD_LEFT" => 546,
        "BTN_DPAD_RIGHT" => 547,
        _ => return None,
    })
}

/// Caminho do mapa em uso (a variável de ambiente vence).
pub fn caminho() -> String {
    std::env::var("GIOCHI_BUTTONS_MAP").unwrap_or_else(|_| CAMINHO_PADRAO.to_string())
}

/// Lê o mapa e devolve `código → nome semântico` (em maiúsculas).
///
/// Mapa ausente ou vazio devolve um mapa vazio, e o app cai no modo livre: o
/// diagnóstico continua possível, só com os nomes `BTN_*`.
pub fn ler(caminho: &str) -> BTreeMap<u16, String> {
    let mut mapa = BTreeMap::new();
    let Ok(texto) = std::fs::read_to_string(caminho) else {
        return mapa;
    };
    for linha in texto.lines() {
        let linha = linha.split('#').next().unwrap_or("");
        let Some((nome, simbolo)) = linha.split_once('=') else {
            continue;
        };
        let (nome, simbolo) = (nome.trim(), simbolo.trim());
        if nome.is_empty() {
            continue;
        }
        if let Some(codigo) = codigo_do_simbolo(simbolo) {
            mapa.insert(codigo, nome.to_ascii_uppercase());
        }
    }
    mapa
}

/// Rótulo de um código: o nome do mapa, ou o símbolo do kernel, ou o número.
pub fn rotulo(mapa: &BTreeMap<u16, String>, codigo: u16) -> String {
    if let Some(nome) = mapa.get(&codigo) {
        return nome.clone();
    }
    let simbolo = nome_do_codigo(codigo);
    if simbolo.is_empty() {
        format!("BTN_{codigo}")
    } else {
        simbolo.to_string()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn mapa_de_teste() -> BTreeMap<u16, String> {
        [
            (305, "A"),
            (304, "B"),
            (307, "X"),
            (308, "Y"),
            (544, "UP"),
            (545, "DOWN"),
            (546, "LEFT"),
            (547, "RIGHT"),
            (315, "START"),
            (314, "SELECT"),
        ]
        .into_iter()
        .map(|(c, n)| (c, n.to_string()))
        .collect()
    }

    #[test]
    fn o_mapa_do_sistema_da_o_nome_do_botao() {
        // Trecho real do `/etc/giochi/buttons.map` (os aparelhos declaram
        // `a = BTN_EAST`).
        let dir = std::env::temp_dir().join("testa-botoes-mapa");
        std::fs::create_dir_all(&dir).unwrap();
        let caminho = dir.join("buttons.map");
        std::fs::write(&caminho, "a = BTN_EAST\nb = BTN_SOUTH\nup = BTN_DPAD_UP\n").unwrap();
        let mapa = ler(caminho.to_str().unwrap());
        assert_eq!(mapa.get(&305).map(String::as_str), Some("A"));
        assert_eq!(mapa.get(&304).map(String::as_str), Some("B"));
        assert_eq!(mapa.get(&544).map(String::as_str), Some("UP"));
    }

    #[test]
    fn comentario_e_linha_sem_igual_nao_quebram_o_mapa() {
        let dir = std::env::temp_dir().join("testa-botoes-mapa-comentario");
        std::fs::create_dir_all(&dir).unwrap();
        let caminho = dir.join("buttons.map");
        std::fs::write(
            &caminho,
            "# contrato do sistema\n\nlixo\na = BTN_EAST  # face direita\n= BTN_SOUTH\nz = BTN_INEXISTENTE\n",
        )
        .unwrap();
        let mapa = ler(caminho.to_str().unwrap());
        assert_eq!(mapa.len(), 1);
        assert_eq!(mapa.get(&305).map(String::as_str), Some("A"));
    }

    #[test]
    fn mapa_ausente_e_mapa_vazio() {
        assert!(ler("/caminho/que/nao/existe").is_empty());
    }

    #[test]
    fn o_rotulo_cai_para_o_simbolo_e_depois_para_o_numero() {
        let mapa = mapa_de_teste();
        assert_eq!(rotulo(&mapa, 305), "A");
        assert_eq!(rotulo(&BTreeMap::new(), 305), "BTN_EAST");
        assert_eq!(rotulo(&BTreeMap::new(), 999), "BTN_999");
    }

    #[test]
    fn os_simbolos_do_kernel_tem_codigo() {
        for (simbolo, codigo) in [
            ("BTN_SOUTH", 304),
            ("BTN_EAST", 305),
            ("BTN_DPAD_RIGHT", 547),
            ("BTN_START", 315),
        ] {
            assert_eq!(codigo_do_simbolo(simbolo), Some(codigo), "{simbolo}");
        }
        assert_eq!(codigo_do_simbolo("BTN_QUALQUER"), None);
    }
}
