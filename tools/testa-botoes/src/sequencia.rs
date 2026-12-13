//! A sequência guiada e o registo do que foi apertado.
//!
//! A pergunta que a ferramenta responde é *"qual botão está errado?"*, e para
//! isso o log não pode depender de alguém a olhar para a tela: cada pressão
//! leva o pedido, o código, o nó e o veredicto, e no fim um bloco diz **todos**
//! os botões que chegaram, com quantas vezes e o resultado de cada passo.

use std::collections::BTreeMap;

/// A ordem em que a sequência pede os botões.
///
/// É a ordem do contrato (`/etc/giochi/buttons.map`), não a do SDL: quem lê a
/// tela é o utilizador, que conhece os rótulos do plástico. Botão que o mapa
/// não declara é simplesmente omitido — pedir `BTN_TL` num aparelho sem ombros
/// travaria a sequência no primeiro passo.
pub const ORDEM: [&str; 10] =
    ["A", "B", "X", "Y", "UP", "DOWN", "LEFT", "RIGHT", "START", "SELECT"];

/// Os **17** botões do contrato, na ordem do guia do GIOCHI-SYSTEM.
///
/// O contrato declara os 17 códigos mesmo quando o plástico não tem o botão
/// (`thumbl`/`thumbr`/`home` faltam em parte dos aparelhos). Por isso esta
/// ordem é opt-in (`--completo`): num aparelho sem esses botões, cada um deles
/// custa três respostas erradas até a sequência seguir, e a passada rápida —
/// a de todos os dias — é a de dez.
pub const ORDEM_COMPLETA: [&str; 17] = [
    "A", "B", "X", "Y", "L", "R", "L2", "R2", "SELECT", "START", "HOME", "THUMBL", "THUMBR", "UP",
    "DOWN", "LEFT", "RIGHT",
];

/// Quantas respostas erradas o mesmo passo aceita antes de ser dado por perdido.
///
/// Sem isto a sequência trava no primeiro botão que não chega — e "trava no
/// passo 2" não diz se o resto do aparelho está bom. Com o limite, uma passada
/// completa produz uma tabela onde cada botão tem veredicto.
pub const TENTATIVAS_POR_PASSO: usize = 3;

/// Um passo da sequência: o nome que se pede e o código que o sistema declara.
#[derive(Debug, Clone)]
pub struct Passo {
    pub nome: String,
    pub codigo: u16,
    pub feito: bool,
    pub acertou: bool,
    /// Quantas respostas este passo recebeu (certas ou erradas).
    pub tentativas: usize,
    /// Último código que chegou, para o veredicto dizer o que veio.
    pub veio: Option<u16>,
}

pub struct Sequencia {
    pub passos: Vec<Passo>,
    pub atual: usize,
    pub acertos: usize,
    pub erros: usize,
    /// Erros seguidos no passo corrente, para desistir dele em vez de travar.
    erros_no_passo: usize,
    /// Última resposta, para a tela: `Some((rótulo, ok))`.
    pub ultimo: Option<(String, bool)>,
    /// Quantas pressões já chegaram, no total.
    ///
    /// Existe porque "premi o mesmo botão outra vez" e "não aconteceu nada"
    /// eram indistinguíveis na tela: o mesmo rótulo, o mesmo desenho.
    pub pressoes: u64,
}

impl Sequencia {
    /// Monta a sequência a partir do mapa (`código → nome`).
    ///
    /// Mapa vazio = sequência vazia, e o app cai no modo livre.
    pub fn do_mapa(mapa: &BTreeMap<u16, String>) -> Self {
        Self::das_ordens(mapa, &ORDEM)
    }

    /// Sequência com os 17 botões do contrato (`--completo`).
    pub fn do_mapa_completo(mapa: &BTreeMap<u16, String>) -> Self {
        Self::das_ordens(mapa, &ORDEM_COMPLETA)
    }

    fn das_ordens(mapa: &BTreeMap<u16, String>, ordem: &[&str]) -> Self {
        let mut passos = Vec::new();
        for nome in ordem {
            let Some((&codigo, _)) = mapa.iter().find(|(_, n)| n.as_str() == *nome) else {
                continue;
            };
            passos.push(Passo {
                nome: (*nome).to_string(),
                codigo,
                feito: false,
                acertou: false,
                tentativas: 0,
                veio: None,
            });
        }
        Self {
            passos,
            atual: 0,
            acertos: 0,
            erros: 0,
            erros_no_passo: 0,
            ultimo: None,
            pressoes: 0,
        }
    }

    pub fn terminou(&self) -> bool {
        self.atual >= self.passos.len()
    }

    /// `true` quando havia passos e todos foram respondidos.
    pub fn concluida(&self) -> bool {
        !self.passos.is_empty() && self.terminou()
    }

    pub fn esperado(&self) -> Option<&Passo> {
        self.passos.get(self.atual)
    }

    /// Nome do que a tela está a pedir, ou `None` se a sequência acabou.
    pub fn pedido_atual(&self) -> Option<&str> {
        self.esperado().map(|p| p.nome.as_str())
    }

    /// Confere uma pressão e devolve a linha de log, se ela merecer registo.
    ///
    /// Errar **não avança** — o passo fica aberto até o botão certo chegar, que
    /// é o que faz o log mostrar o mesmo erro repetido. Repetição num log é
    /// sinal de "este botão não chega", não ruído. Passadas
    /// [`TENTATIVAS_POR_PASSO`] tentativas o passo é dado por perdido e a
    /// sequência segue: um botão em falta não pode esconder o estado dos outros.
    pub fn conferir(&mut self, rotulo: &str, codigo: u16) -> Option<String> {
        if self.terminou() {
            return None;
        }
        let passo = &mut self.passos[self.atual];
        let (esperado_nome, esperado_codigo) = (passo.nome.clone(), passo.codigo);
        let acertou = codigo == esperado_codigo;
        passo.feito = true;
        passo.acertou = acertou;
        passo.tentativas += 1;
        passo.veio = Some(codigo);

        let mut linha = if acertou {
            self.acertos += 1;
            self.erros_no_passo = 0;
            self.atual += 1;
            format!("{esperado_nome} esperado={esperado_codigo} obtido={codigo} OK")
        } else {
            self.erros += 1;
            self.erros_no_passo += 1;
            let mut linha = format!(
                "{esperado_nome} esperado={esperado_codigo} obtido={codigo} ERRO (veio {rotulo})"
            );
            if self.erros_no_passo >= TENTATIVAS_POR_PASSO {
                linha.push_str(&format!(
                    " | {esperado_nome} NAO CHEGOU apos {TENTATIVAS_POR_PASSO} tentativas, seguindo"
                ));
                self.atual += 1;
                self.erros_no_passo = 0;
            }
            linha
        };
        self.ultimo = Some((rotulo.to_string(), acertou));
        if self.concluida() {
            linha.push_str(&format!(
                "\nFIM {}/{} ok, {} erro(s)",
                self.acertos,
                self.passos.len(),
                self.erros
            ));
        }
        Some(linha)
    }

    /// Uma linha com o veredicto de cada passo, para o fecho do log.
    pub fn veredicto(&self) -> String {
        if self.passos.is_empty() {
            return "veredicto: modo livre (mapa sem botões)".to_string();
        }
        let partes: Vec<String> = self
            .passos
            .iter()
            .map(|p| {
                if !p.feito {
                    format!("{}=NAO TESTADO", p.nome)
                } else if p.acertou {
                    format!("{}=OK", p.nome)
                } else if p.tentativas >= TENTATIVAS_POR_PASSO {
                    format!("{}=NAO CHEGOU", p.nome)
                } else {
                    format!("{}=ERRO", p.nome)
                }
            })
            .collect();
        format!("veredicto: {}", partes.join(" | "))
    }

    /// Resumo de uma linha para o fecho do log.
    pub fn resumo(&self) -> String {
        format!("{}/{} ok, {} erro(s)", self.acertos, self.passos.len(), self.erros)
    }
}

/// Um botão que chegou, quantas vezes, e como se chama.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aperto {
    pub rotulo: String,
    pub vezes: u64,
}

/// Todos os botões apertados na sessão.
///
/// É o que responde, no fim, à pergunta "quais botões foram apertados?" sem
/// obrigar a ler as linhas de pressão uma a uma.
#[derive(Debug, Default)]
pub struct Apertos {
    por_codigo: BTreeMap<u16, Aperto>,
}

impl Apertos {
    pub fn contar(&mut self, codigo: u16, rotulo: &str) {
        let aperto = self
            .por_codigo
            .entry(codigo)
            .or_insert_with(|| Aperto { rotulo: rotulo.to_string(), vezes: 0 });
        aperto.vezes += 1;
        // O rótulo pode mudar quando o contrato aparece (a fonte e o mapa são
        // relidos); o mais recente é o que corresponde ao que a tela mostrou.
        aperto.rotulo = rotulo.to_string();
    }

    pub fn total(&self) -> u64 {
        self.por_codigo.values().map(|a| a.vezes).sum()
    }

    /// `A(305) x2, B(304) x1` — a lista que vai para o log e para a tela.
    pub fn lista(&self) -> String {
        let partes: Vec<String> = self
            .por_codigo
            .iter()
            .map(|(codigo, aperto)| format!("{}({codigo}) x{}", aperto.rotulo, aperto.vezes))
            .collect();
        if partes.is_empty() {
            "nenhum".to_string()
        } else {
            partes.join(", ")
        }
    }

    /// Só os rótulos, na ordem em que os códigos são lidos.
    pub fn rotulos(&self) -> Vec<&str> {
        self.por_codigo.values().map(|a| a.rotulo.as_str()).collect()
    }
}

/// Mapa de referência dos testes (os três aparelhos declaram estes nomes).
#[cfg(test)]
pub fn mapa_de_teste() -> BTreeMap<u16, String> {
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

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_sequencia_segue_a_ordem_do_contrato() {
        let seq = Sequencia::do_mapa(&mapa_de_teste());
        let nomes: Vec<&str> = seq.passos.iter().map(|p| p.nome.as_str()).collect();
        assert_eq!(nomes, ORDEM.to_vec());
        // O primeiro passo tem de ser o código que o mapa declara, não 304.
        assert_eq!(seq.passos[0].codigo, 305, "A é BTN_EAST nestes aparelhos");
    }

    #[test]
    fn o_modo_completo_cobre_os_17_botoes_do_contrato() {
        // O mapa do R35S declara os 17 (l, r, l2, r2, home, thumbl, thumbr
        // incluídos) — é o layout do contrato, mesmo quando o plástico não tem
        // todos.
        let mut mapa = mapa_de_teste();
        for (codigo, nome) in
            [(310, "L"), (311, "R"), (312, "L2"), (313, "R2"), (316, "HOME"), (317, "THUMBL"), (318, "THUMBR")]
        {
            mapa.insert(codigo, nome.to_string());
        }
        let completo = Sequencia::do_mapa_completo(&mapa);
        assert_eq!(completo.passos.len(), 17);
        let nomes: Vec<&str> = completo.passos.iter().map(|p| p.nome.as_str()).collect();
        assert_eq!(nomes, ORDEM_COMPLETA.to_vec());
        assert_eq!(completo.passos[0].codigo, 305, "A é BTN_EAST");
        assert_eq!(completo.passos[11].codigo, 317, "THUMBL é 317");

        // O modo rápido continua com dez, mesmo com o mapa de 17.
        assert_eq!(Sequencia::do_mapa(&mapa).passos.len(), 10);
    }

    #[test]
    fn botao_que_o_mapa_nao_declara_nao_entra_na_sequencia() {
        let mapa: BTreeMap<u16, String> =
            [(305, "A".to_string()), (304, "B".to_string())].into_iter().collect();
        assert_eq!(Sequencia::do_mapa(&mapa).passos.len(), 2);
    }

    #[test]
    fn a_sequencia_segue_o_mapa_e_nao_a_convencao_do_sdl() {
        // O teste que teria apanhado o defeito do `cobrinha` 1.1.2.
        let sdl: BTreeMap<u16, String> =
            [(304, "A".to_string()), (305, "B".to_string())].into_iter().collect();
        let sistema: BTreeMap<u16, String> =
            [(305, "A".to_string()), (304, "B".to_string())].into_iter().collect();
        assert_eq!(Sequencia::do_mapa(&sistema).passos[0].codigo, 305);
        assert_eq!(Sequencia::do_mapa(&sdl).passos[0].codigo, 304);
    }

    #[test]
    fn o_pedido_avanca_junto_com_a_sequencia() {
        let mut seq = Sequencia::do_mapa(&mapa_de_teste());
        let mut pedidos = Vec::new();
        while let Some(p) = seq.pedido_atual() {
            pedidos.push(p.to_string());
            let codigo = seq.passos[seq.atual].codigo;
            seq.conferir("?", codigo);
        }
        assert_eq!(pedidos, ORDEM.to_vec());
        assert!(seq.pedido_atual().is_none());
        assert!(seq.concluida());
    }

    #[test]
    fn errar_nao_avanca_e_conta_erro() {
        let mut seq = Sequencia::do_mapa(&mapa_de_teste());
        let linha = seq.conferir("B", 304).expect("linha");
        assert!(linha.contains("ERRO"), "{linha}");
        assert_eq!(seq.atual, 0);
        assert_eq!(seq.erros, 1);
        assert_eq!(seq.pedido_atual(), Some("A"));
    }

    #[test]
    fn ao_terceiro_erro_o_passo_e_dado_por_perdido() {
        let mut seq = Sequencia::do_mapa(&mapa_de_teste());
        seq.conferir("B", 304);
        seq.conferir("B", 304);
        let linha = seq.conferir("B", 304).expect("linha");
        assert!(linha.contains("NAO CHEGOU"), "{linha}");
        assert_eq!(seq.atual, 1);
        assert_eq!(seq.pedido_atual(), Some("B"));
    }

    #[test]
    fn o_log_diz_o_que_a_tela_pedia_antes_de_cada_pressao() {
        let mut seq = Sequencia::do_mapa(&mapa_de_teste());
        let pedia = seq.pedido_atual().unwrap().to_string();
        assert_eq!(pedia, "A");
        let veredicto = seq.conferir("B", 304).unwrap();
        let linha = format!("pedia={pedia} veio=B codigo=304 | {veredicto}");
        assert!(linha.contains("pedia=A"), "{linha}");
        assert!(linha.contains("veio=B"), "{linha}");
        assert!(linha.contains("codigo=304"), "{linha}");
        assert!(linha.contains("esperado=305"), "{linha}");
        assert!(linha.contains("ERRO"), "{linha}");
    }

    #[test]
    fn o_veredicto_distingue_erro_de_nao_chegou() {
        let mut seq = Sequencia::do_mapa(&mapa_de_teste());
        for _ in 0..TENTATIVAS_POR_PASSO {
            seq.conferir("B", 304);
        }
        let v = seq.veredicto();
        assert!(v.contains("A=NAO CHEGOU"), "{v}");
        assert!(v.contains("B=NAO TESTADO"), "{v}");
        assert!(v.contains("X=NAO TESTADO"), "{v}");
    }

    #[test]
    fn um_erro_seguido_de_acerto_deixa_o_passo_em_ok() {
        // O passo fica aberto depois do erro; o acerto seguinte é que conta.
        let mut seq = Sequencia::do_mapa(&mapa_de_teste());
        seq.conferir("B", 304);
        seq.conferir("A", 305);
        let v = seq.veredicto();
        assert!(v.contains("A=OK"), "{v}");
        assert_eq!(seq.erros, 1);
        assert_eq!(seq.acertos, 1);
    }

    #[test]
    fn o_resumo_conta_acertos_e_erros() {
        let mut seq = Sequencia::do_mapa(&mapa_de_teste());
        seq.conferir("A", 305);
        seq.conferir("X", 307);
        assert_eq!(seq.resumo(), "1/10 ok, 1 erro(s)");
    }

    #[test]
    fn a_lista_de_apertos_conta_repeticoes() {
        let mut apertos = Apertos::default();
        apertos.contar(305, "A");
        apertos.contar(305, "A");
        apertos.contar(304, "B");
        assert_eq!(apertos.total(), 3);
        assert_eq!(apertos.lista(), "B(304) x1, A(305) x2");
        assert_eq!(apertos.rotulos(), vec!["B", "A"]);
    }

    #[test]
    fn a_lista_vazia_diz_nenhum() {
        assert_eq!(Apertos::default().lista(), "nenhum");
        assert_eq!(Apertos::default().total(), 0);
    }

    #[test]
    fn modo_livre_nao_tem_passos_nem_veredicto_de_botao() {
        let seq = Sequencia::do_mapa(&BTreeMap::new());
        assert!(seq.passos.is_empty());
        assert!(!seq.concluida(), "sequência vazia não está 'completa'");
        assert!(seq.veredicto().contains("modo livre"));
    }
}
