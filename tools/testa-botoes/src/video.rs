//! Orientação e tamanho do painel.
//!
//! A engine abre a janela no tamanho **nativo** do painel. O X55 é retrato
//! (720×1280) e o aparelho usa-se na horizontal, então o kernel leva
//! `fbcon=rotate:3` para o console — e essa rotação não vale para quem desenha
//! por GL. Quem desenha tem de girar, que é o que este módulo decide.
//!
//! A precedência é a mesma dos jogos, de propósito: um comando que gira um app
//! tem de girar o outro, senão a medição de um mente sobre o outro.
//! `GIOCHI_ROTATE` → `TESTA_BOTOES_ROTACAO` → config do utilizador →
//! `fbcon/rotate` → `fbcon=rotate:N` do cmdline → formato do painel.

use std::fmt;

/// Quantos graus o desenho é girado para caber no painel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rotacao {
    Nenhuma,
    Cw90,
    Meia,
    Ccw90,
}

impl Rotacao {
    /// Converte o inteiro de `fbcon/rotate` (`0..=3`, sentido horário).
    pub fn do_numero(valor: i32) -> Option<Self> {
        match valor.rem_euclid(4) {
            0 => Some(Rotacao::Nenhuma),
            1 => Some(Rotacao::Cw90),
            2 => Some(Rotacao::Meia),
            3 => Some(Rotacao::Ccw90),
            _ => None,
        }
    }

    /// Converte o texto de `GIOCHI_ROTATE`/`TESTA_BOTOES_ROTACAO`.
    ///
    /// Aceita o número do kernel e os nomes que o resto do sistema usa.
    pub fn do_valor(valor: &str) -> Option<Self> {
        match valor.trim().to_ascii_lowercase().as_str() {
            "0" | "none" | "nenhuma" => Some(Rotacao::Nenhuma),
            "90" | "cw" | "cw90" => Some(Rotacao::Cw90),
            "180" | "meia" | "half" => Some(Rotacao::Meia),
            "270" | "ccw" | "ccw90" => Some(Rotacao::Ccw90),
            _ => None,
        }
    }

    /// Troca as medidas do desenho? (só os giros de 90°).
    pub fn troca_eixos(self) -> bool {
        matches!(self, Rotacao::Cw90 | Rotacao::Ccw90)
    }

    /// Gira um retângulo do espaço lógico para o espaço físico.
    ///
    /// Recebe coordenadas de **meio aberto** (`w`/`h` já dentro do retângulo) e
    /// devolve o mesmo retângulo no buffer do painel. As três fórmulas foram
    /// conferidas contra os cantos: um retângulo que cobre a tela inteira tem de
    /// cobrir o painel inteiro depois de girado.
    pub fn retangulo(self, logico: (i32, i32), x: i32, y: i32, w: i32, h: i32) -> (i32, i32, i32, i32) {
        match self {
            Rotacao::Nenhuma => (x, y, w, h),
            Rotacao::Cw90 => (logico.1 - y - h, x, h, w),
            Rotacao::Meia => (logico.0 - x - w, logico.1 - y - h, w, h),
            Rotacao::Ccw90 => (y, logico.0 - x - w, h, w),
        }
    }
}

impl fmt::Display for Rotacao {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let texto = match self {
            Rotacao::Nenhuma => "nenhuma",
            Rotacao::Cw90 => "90 cw",
            Rotacao::Meia => "180",
            Rotacao::Ccw90 => "90 ccw (270 cw)",
        };
        f.write_str(texto)
    }
}

const CAMINHO_FBCON: &str = "/sys/class/graphics/fbcon/rotate";
const CAMINHO_USUARIO: &str = "/user/.config/giochi/rotation";
const CAMINHO_CMDLINE: &str = "/proc/cmdline";

/// Medidas do espaço lógico a partir do painel físico.
pub fn projetar(rotacao: Rotacao, painel: (u32, u32)) -> (u32, u32) {
    if rotacao.troca_eixos() {
        (painel.1, painel.0)
    } else {
        painel
    }
}

fn do_arquivo(caminho: &str) -> Option<Rotacao> {
    let texto = std::fs::read_to_string(caminho).ok()?;
    Rotacao::do_numero(texto.trim().parse().ok()?)
}

/// Lê `fbcon=rotate:N` do `/proc/cmdline`.
pub fn do_cmdline(texto: &str) -> Option<i32> {
    texto
        .split_whitespace()
        .find_map(|arg| arg.strip_prefix("fbcon=rotate:"))
        .and_then(|valor| valor.parse().ok())
}

/// Deduz o giro pelo formato do painel: retrato quase sempre é usado deitado.
pub fn deduzir(largura: u32, altura: u32) -> Rotacao {
    if altura > largura {
        Rotacao::Ccw90
    } else {
        Rotacao::Nenhuma
    }
}

/// Decide a rotação e de onde ela veio (a fonte vai para o log).
pub fn resolver(largura: u32, altura: u32) -> (Rotacao, &'static str) {
    for (variavel, fonte) in [
        ("GIOCHI_ROTATE", "GIOCHI_ROTATE"),
        ("TESTA_BOTOES_ROTACAO", "TESTA_BOTOES_ROTACAO"),
    ] {
        if let Ok(texto) = std::env::var(variavel) {
            if let Some(rotacao) = Rotacao::do_valor(&texto) {
                return (rotacao, fonte);
            }
        }
    }
    if let Some(rotacao) = do_arquivo(CAMINHO_USUARIO) {
        return (rotacao, "config do usuario");
    }

    // O sysfs é o estado em tempo de execução e vence quando diz algo. Só quando
    // ele diz zero o cmdline é consultado — medido no X55 em 07/11/2026: o
    // cmdline pedia 3 e o sysfs respondia 0.
    let sysfs = do_arquivo(CAMINHO_FBCON);
    if !matches!(sysfs, Some(Rotacao::Nenhuma) | None) {
        return (sysfs.unwrap_or(Rotacao::Nenhuma), "sistema (fbcon/rotate)");
    }
    if let Ok(cmdline) = std::fs::read_to_string(CAMINHO_CMDLINE) {
        if let Some(numero) = do_cmdline(&cmdline) {
            if numero != 0 {
                if let Some(rotacao) = Rotacao::do_numero(numero) {
                    return (rotacao, "sistema (cmdline)");
                }
            }
        }
    }
    if let Some(rotacao) = sysfs {
        return (rotacao, "sistema (fbcon/rotate)");
    }
    (deduzir(largura, altura), "formato do painel")
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn sem_giro_o_projeto_e_o_painel() {
        assert_eq!(projetar(Rotacao::Nenhuma, (640, 480)), (640, 480));
        assert_eq!(projetar(Rotacao::Meia, (640, 480)), (640, 480));
    }

    #[test]
    fn com_giro_as_medidas_trocam() {
        assert_eq!(projetar(Rotacao::Ccw90, (720, 1280)), (1280, 720));
        assert_eq!(projetar(Rotacao::Cw90, (720, 1280)), (1280, 720));
    }

    #[test]
    fn o_retangulo_inteiro_cobre_o_painel_depois_de_girado() {
        // O erro clássico é sair pela borda por um pixel de sinal trocado.
        let design = (1280i32, 720i32);
        for rotacao in [Rotacao::Nenhuma, Rotacao::Cw90, Rotacao::Meia, Rotacao::Ccw90] {
            let (x, y, w, h) = rotacao.retangulo(design, 0, 0, design.0, design.1);
            let painel = if rotacao.troca_eixos() { (720, 1280) } else { (1280, 720) };
            assert_eq!((x, y), (0, 0), "{rotacao:?}: canto");
            assert_eq!((w, h), painel, "{rotacao:?}: medidas");
        }
    }

    #[test]
    fn os_cantos_do_retangulo_pequeno_ficam_dentro_do_painel() {
        let design = (1280i32, 720i32);
        for rotacao in [Rotacao::Nenhuma, Rotacao::Cw90, Rotacao::Meia, Rotacao::Ccw90] {
            let (x, y, w, h) = rotacao.retangulo(design, 1200, 650, 60, 40);
            let (pw, ph) = if rotacao.troca_eixos() { (720, 1280) } else { (1280, 720) };
            assert!(x >= 0 && y >= 0, "{rotacao:?}: canto negativo");
            assert!(x + w <= pw && y + h <= ph, "{rotacao:?}: estoura o painel");
            let esperado = if rotacao.troca_eixos() { (40, 60) } else { (60, 40) };
            assert_eq!((w, h), esperado, "{rotacao:?}: tamanho");
        }
    }

    #[test]
    fn dois_giros_de_noventa_voltam_ao_lugar() {
        let design = (1280i32, 720i32);
        // 90° cw seguido de 90° ccw = identidade. Compara o canto e as medidas.
        let (x, y, w, h) = Rotacao::Cw90.retangulo(design, 10, 20, 30, 40);
        let (x, y, w, h) = Rotacao::Ccw90.retangulo((720, 1280), x, y, w, h);
        assert_eq!((x, y, w, h), (10, 20, 30, 40));
    }

    #[test]
    fn o_numero_do_kernel_vira_giro() {
        assert_eq!(Rotacao::do_numero(0), Some(Rotacao::Nenhuma));
        assert_eq!(Rotacao::do_numero(1), Some(Rotacao::Cw90));
        assert_eq!(Rotacao::do_numero(2), Some(Rotacao::Meia));
        assert_eq!(Rotacao::do_numero(3), Some(Rotacao::Ccw90));
        assert_eq!(Rotacao::do_numero(4), Some(Rotacao::Nenhuma));
    }

    #[test]
    fn o_cmdline_entrega_o_numero() {
        assert_eq!(do_cmdline("console=tty1 fbcon=rotate:3 quiet"), Some(3));
        assert_eq!(do_cmdline("console=tty1 quiet"), None);
        assert_eq!(do_cmdline("fbcon=rotate:x"), None);
    }

    #[test]
    fn painel_retrato_sem_pista_nenhuma_e_usado_deitado() {
        assert_eq!(deduzir(720, 1280), Rotacao::Ccw90);
        assert_eq!(deduzir(640, 480), Rotacao::Nenhuma);
    }
}
