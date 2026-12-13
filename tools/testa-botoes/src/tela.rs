//! Superfície lógica de desenho.
//!
//! Tudo é escrito em coordenadas de **paisagem** (largura ≥ altura) e convertido
//! para o buffer físico no momento de emitir o retângulo. A rotação do painel
//! deixa de ser um caso especial no meio do layout: só existe dentro de
//! [`video::Rotacao::retangulo`], e o resto do desenho nunca sabe dela.

use crate::fonte;
use crate::video::Rotacao;

/// Cor RGB de 8 bits por canal, como o olho e o código antigo a escreviam.
pub type Cor = [u8; 3];

pub const FUNDO: Cor = [0x10, 0x10, 0x18];
pub const TITULO: Cor = [0x40, 0xc0, 0xff];
pub const LINHA: Cor = [0x40, 0x60, 0xa0];
pub const CLARO: Cor = [0xf0, 0xf0, 0xf0];
pub const APAGADO: Cor = [0x70, 0x80, 0x90];
pub const INSTRUCAO: Cor = [0xd0, 0xc0, 0x60];
pub const ACERTO: Cor = [0x50, 0xd0, 0xa0];
pub const ERRO: Cor = [0xe0, 0x50, 0x40];
pub const CONTADOR: Cor = [0x80, 0x60, 0xc0];
pub const AGORA: Cor = [0x90, 0x90, 0xb0];
pub const BARRA_FUNDO: Cor = [0x30, 0x30, 0x40];

/// Um retângulo já no espaço **físico** do painel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retangulo {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub cor: Cor,
}

/// Buffer de retângulos do quadro.
pub struct Tela {
    /// Medidas do espaço lógico (paisagem).
    pub largura: u32,
    pub altura: u32,
    /// Medidas do painel físico.
    pub fisica: (u32, u32),
    rotacao: Rotacao,
    pub retangulos: Vec<Retangulo>,
}

impl Tela {
    pub fn nova(largura: u32, altura: u32, rotacao: Rotacao) -> Self {
        let fisica = if rotacao.troca_eixos() { (altura, largura) } else { (largura, altura) };
        Self { largura, altura, fisica, rotacao, retangulos: Vec::new() }
    }

    /// Preenche o quadro inteiro com uma cor.
    pub fn limpar(&mut self, cor: Cor) {
        self.retangulos.clear();
        let (w, h) = self.fisica;
        self.retangulos.push(Retangulo { x: 0, y: 0, w: w as i32, h: h as i32, cor });
    }

    /// Um retângulo em coordenadas lógicas.
    ///
    /// Retângulo de tamanho zero não é emitido: são dezenas por quadro (barras
    /// de progresso no início, separadores sem conteúdo) e um deles viraria uma
    /// malha degenerada a cada desenho.
    pub fn retangulo(&mut self, x: i32, y: i32, w: i32, h: i32, cor: Cor) {
        if w <= 0 || h <= 0 {
            return;
        }
        let (x, y, w, h) =
            self.rotacao.retangulo((self.largura as i32, self.altura as i32), x, y, w, h);
        self.retangulos.push(Retangulo { x, y, w, h, cor });
    }

    /// Desenha texto com a fonte 5×7, ampliada por `escala`.
    pub fn texto(&mut self, x: i32, y: i32, s: &str, escala: i32, cor: Cor) {
        let escala = escala.max(1);
        let mut cx = x;
        for c in s.chars() {
            if let Some(colunas) = fonte::glifo(c) {
                for (i, coluna) in colunas.iter().enumerate() {
                    for linha in 0..fonte::ALTURA {
                        if coluna & (1 << linha) != 0 {
                            self.retangulo(
                                cx + i as i32 * escala,
                                y + linha as i32 * escala,
                                escala,
                                escala,
                                cor,
                            );
                        }
                    }
                }
            }
            cx += (fonte::LARGURA as i32 + 1) * escala;
        }
    }

    /// Largura em pixels de um texto nesta escala.
    pub fn largura_texto(s: &str, escala: i32) -> i32 {
        s.chars().count() as i32 * (fonte::LARGURA as i32 + 1) * escala.max(1)
    }

    /// Altura em pixels de uma linha nesta escala.
    pub fn altura_texto(escala: i32) -> i32 {
        fonte::ALTURA as i32 * escala.max(1)
    }

    /// Desenha texto centrado na largura lógica.
    ///
    /// Centra a **tinta**, não a caixa: `largura_texto` conta o espaço entre
    /// letras, e usá-lo inteiro empurrava o texto meio espaço para a esquerda
    /// (medido: 8 px num painel de 960).
    pub fn texto_centrado(&mut self, y: i32, s: &str, escala: i32, cor: Cor) {
        let letras = s.chars().count() as i32;
        let tinta = if letras == 0 { 0 } else { (letras * 6 - 1) * escala.max(1) };
        let x = (self.largura as i32 - tinta) / 2;
        self.texto(x.max(0), y, s, escala, cor);
    }

    /// Maior escala que faz o texto caber em `limite` pixels de largura.
    pub fn escala_que_cabe(s: &str, limite: i32, maxima: i32) -> i32 {
        let mut escala = maxima.max(1);
        while escala > 1 && Self::largura_texto(s, escala) > limite {
            escala -= 1;
        }
        escala
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn limpar_deixa_um_retangulo_do_tamanho_do_painel() {
        let mut tela = Tela::nova(1280, 720, Rotacao::Ccw90);
        tela.limpar(FUNDO);
        assert_eq!(tela.retangulos.len(), 1);
        assert_eq!(
            tela.retangulos[0],
            Retangulo { x: 0, y: 0, w: 720, h: 1280, cor: FUNDO }
        );
    }

    #[test]
    fn texto_emite_um_retangulo_por_pixel_aceso() {
        let mut tela = Tela::nova(640, 480, Rotacao::Nenhuma);
        tela.texto(0, 0, "A", 1, CLARO);
        let esperado: i32 = (0..fonte::LARGURA)
            .map(|i| (0..fonte::ALTURA).filter(|l| fonte::glifo('A').unwrap()[i] & (1 << l) != 0).count() as i32)
            .sum();
        assert_eq!(tela.retangulos.len() as i32, esperado);
    }

    #[test]
    fn texto_vazio_nao_emite_nada() {
        let mut tela = Tela::nova(640, 480, Rotacao::Nenhuma);
        tela.texto(0, 0, "", 3, CLARO);
        assert!(tela.retangulos.is_empty());
    }

    #[test]
    fn retangulo_de_tamanho_zero_e_ignorado() {
        let mut tela = Tela::nova(640, 480, Rotacao::Nenhuma);
        tela.retangulo(10, 10, 0, 5, CLARO);
        tela.retangulo(10, 10, 5, 0, CLARO);
        tela.retangulo(10, 10, -5, 5, CLARO);
        assert!(tela.retangulos.is_empty());
    }

    #[test]
    fn a_largura_do_texto_e_a_que_o_desenho_usa() {
        assert_eq!(Tela::largura_texto("AB", 3), 2 * 6 * 3);
        assert_eq!(Tela::largura_texto("", 9), 0);
        assert_eq!(Tela::altura_texto(4), 7 * 4);
    }

    #[test]
    fn a_escala_que_cabe_respeita_o_limite() {
        for escala in 1..=9 {
            let largura = Tela::largura_texto("PRIMA: START", escala);
            let escolhida = Tela::escala_que_cabe("PRIMA: START", largura, 9);
            assert!(Tela::largura_texto("PRIMA: START", escolhida) <= largura);
            assert!(escolhida >= 1);
        }
        assert_eq!(Tela::escala_que_cabe("A", 4, 9), 1);
    }

    #[test]
    fn o_texto_centrado_fica_no_meio_da_tela() {
        // A caixa do texto inclui o espaço depois da última letra; centrar por
        // ela deslocava a tinta para a esquerda.
        let mut tela = Tela::nova(100, 40, Rotacao::Nenhuma);
        tela.texto_centrado(0, "AB", 1, CLARO);
        let x0 = tela.retangulos.iter().map(|r| r.x).min().unwrap();
        let x1 = tela.retangulos.iter().map(|r| r.x + r.w).max().unwrap();
        let esperado = (100 - 11) / 2;
        assert_eq!((x0, x1), (esperado, esperado + 11), "tinta de 11 px centrada em 100");
    }

    #[test]
    fn o_texto_gira_junto_com_a_tela() {
        // No X55 o texto tem de sair deitado com o resto: se as letras não
        // girassem, o título apareceria a correr na vertical.
        let mut tela = Tela::nova(1280, 720, Rotacao::Ccw90);
        tela.retangulo(0, 0, 10, 10, CLARO);
        let r = tela.retangulos[0];
        assert_eq!((r.x, r.y, r.w, r.h), (0, 1280 - 10, 10, 10));
    }
}
