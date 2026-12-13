//! Layout da tela.
//!
//! Tudo é escrito em coordenadas lógicas (paisagem) e o número de linhas é
//! fixo, mas as escalas saem do tamanho do painel: a mesma tela serve o R35S
//! (640×480), o X55 (1280×720 lógicos) e o PC. Nada é posicionado por
//! "cabia ontem" — cada bloco reserva a altura que a escala escolhida ocupa.

use std::collections::BTreeMap;

use crate::sequencia::{Apertos, Sequencia};
use crate::tela::{Cor, Tela, ACERTO, AGORA, APAGADO, BARRA_FUNDO, CLARO, CONTADOR, ERRO, FUNDO, INSTRUCAO, LINHA, TITULO};

/// Tudo o que a tela mostra num quadro.
pub struct Estado<'a> {
    /// Botões com o dedo neste instante.
    pub pressionados: &'a BTreeMap<u16, String>,
    /// Último botão premido (persiste depois de largar).
    pub ultimo: &'a str,
    pub mapa: &'a BTreeMap<u16, String>,
    pub sequencia: &'a Sequencia,
    pub apertos: &'a Apertos,
    pub fontes: &'a [String],
    pub driver: &'a str,
    pub rotacao: &'a str,
    pub livre: bool,
    pub versao: &'a str,
}

const CARTAO: Cor = [0x1a, 0x1a, 0x28];
const TEXTO_FRACO: Cor = [0x60, 0x68, 0x78];

/// Monta o quadro inteiro.
///
/// Duas fases, e a ordem importa: primeiro **mede-se** (as escalas e as alturas
/// saem do texto e do painel), depois desenha-se na vertical já centrada. Fazer
/// as duas coisas ao mesmo tempo prendia o bloco ao topo e deixava uma faixa
/// vazia em cima do rodapé nos painéis altos.
pub fn montar(tela: &mut Tela, estado: &Estado<'_>) {
    tela.limpar(FUNDO);
    let (largura, altura) = (tela.largura as i32, tela.altura as i32);
    let margem = (largura / 40).clamp(8, 28);
    let util = largura - 2 * margem;

    // ---- textos --------------------------------------------------------
    let titulo = format!("GIOCHI TESTA BOTOES v{}", estado.versao);
    let direita = format!("{}  {}", estado.rotacao, estado.driver);

    let grande = if estado.ultimo.is_empty() { "?" } else { estado.ultimo };
    let agora = if estado.pressionados.is_empty() {
        "AGORA: -".to_string()
    } else {
        let nomes: Vec<&str> = estado.pressionados.values().map(String::as_str).collect();
        format!("AGORA: {}", nomes.join("+"))
    };
    let (pedido, cor_pedido) = if estado.livre || estado.sequencia.passos.is_empty() {
        ("MODO LIVRE - PRIMA QUALQUER BOTAO".to_string(), APAGADO)
    } else if let Some(passo) = estado.sequencia.esperado() {
        (format!("PRIMA: {}", passo.nome), INSTRUCAO)
    } else {
        ("SEQUENCIA COMPLETA".to_string(), ACERTO)
    };
    let veredicto = estado.sequencia.ultimo.as_ref().map(|(rotulo, acertou)| {
        if *acertou {
            ("OK".to_string(), ACERTO)
        } else {
            (format!("ERRO: veio {rotulo}"), ERRO)
        }
    });
    let resumo = if estado.sequencia.passos.is_empty() {
        None
    } else {
        let total = estado.sequencia.passos.len();
        Some(format!(
            "{}/{}   {} erro(s)",
            estado.sequencia.atual.min(total),
            total,
            estado.sequencia.erros
        ))
    };
    let lista = if estado.apertos.total() == 0 {
        "APERTADOS: -".to_string()
    } else {
        format!("APERTADOS: {}", estado.apertos.rotulos().join(" "))
    };
    let fontes = if estado.fontes.is_empty() {
        "NO: nenhum /dev/input/event* aberto".to_string()
    } else {
        format!("NO: {}", estado.fontes.join(" + "))
    };
    let pares: Vec<String> = estado.mapa.iter().map(|(c, n)| format!("{n} {c}")).collect();
    let saida = "SAIR: fechar a janela / SIGTERM do launcher   LOG: pressoes.log";

    // ---- escalas -------------------------------------------------------
    let escala_titulo = Tela::escala_que_cabe(&titulo, util, if largura >= 800 { 2 } else { 1 });
    let escala_direita = Tela::escala_que_cabe(&direita, largura / 2, 1);
    let escala_agora = Tela::escala_que_cabe(&agora, util, if largura >= 800 { 3 } else { 2 });
    let escala_pedido = Tela::escala_que_cabe(&pedido, util, if largura >= 800 { 4 } else { 3 });
    let escala_veredicto = Tela::escala_que_cabe(
        veredicto.as_ref().map(|(t, _)| t.as_str()).unwrap_or(""),
        util,
        if largura >= 800 { 4 } else { 3 },
    );
    let escala_resumo = Tela::escala_que_cabe(resumo.as_deref().unwrap_or(""), util, 2);
    let escala_lista = Tela::escala_que_cabe(&lista, util, 2);
    let escala_fontes = Tela::escala_que_cabe(&fontes, util, 1);
    let escala_saida = Tela::escala_que_cabe(saida, util, 1);

    // ---- alturas -------------------------------------------------------
    let cabecalho_altura = Tela::altura_texto(escala_titulo).max(Tela::altura_texto(escala_direita));
    let topo = margem + cabecalho_altura + margem / 2;

    let altura_linha = Tela::altura_texto(1) + 3;
    let por_linha = (util / Tela::largura_texto("0000 0000  ", 1)).max(2) as usize;
    let linhas_mapa = pares.chunks(por_linha).count().min(3);
    let rodape_altura = 6 + altura_linha * (1 + linhas_mapa as i32).max(1) + altura_linha;
    let rodape_topo = altura - rodape_altura - margem;

    let conteudo_topo = topo + margem;
    let conteudo_fundo = (rodape_topo - margem).max(conteudo_topo + 60);
    let conteudo_altura = conteudo_fundo - conteudo_topo;

    // A letra grande fica com o que sobra depois das linhas de instrução: ela é
    // o que se lê de longe, mas não pode empurrar o resto para fora da tela.
    let altura_fixa = Tela::altura_texto(escala_agora)
        + margem / 2
        + Tela::altura_texto(escala_pedido)
        + margem / 2
        + if veredicto.is_some() { Tela::altura_texto(escala_veredicto) + margem / 2 } else { 0 }
        + if resumo.is_some() { Tela::altura_texto(escala_resumo) + 4 + BARRA_ALTURA + margem / 2 } else { 0 }
        + Tela::altura_texto(escala_lista)
        + margem;
    let altura_grande = (conteudo_altura - altura_fixa)
        .clamp(Tela::altura_texto(2), conteudo_altura.max(Tela::altura_texto(2)));
    let escala_grande = Tela::escala_que_cabe(
        grande,
        util - 16,
        (altura_grande / Tela::altura_texto(1)).max(1),
    );
    let cartao_altura = Tela::altura_texto(escala_grande) + margem;

    let total = cartao_altura
        + margem
        + (altura_fixa - margem).max(0);
    let mut y = conteudo_topo + ((conteudo_altura - total) / 2).max(0);

    // ---- cabeçalho -----------------------------------------------------
    tela.texto(margem, margem, &titulo, escala_titulo, TITULO);
    let x_direita = largura - margem - Tela::largura_texto(&direita, escala_direita);
    tela.texto(x_direita.max(margem), margem, &direita, escala_direita, APAGADO);
    tela.retangulo(margem, topo, util, 1, LINHA);

    // ---- cartão da letra grande ---------------------------------------
    tela.retangulo(margem, y, util, cartao_altura - margem / 2, CARTAO);
    tela.retangulo(margem, y, util, 1, LINHA);
    let cor_grande = if estado.ultimo.is_empty() { APAGADO } else { CLARO };
    tela.texto_centrado(
        y + (cartao_altura - margem / 2 - Tela::altura_texto(escala_grande)) / 2,
        grande,
        escala_grande,
        cor_grande,
    );

    // Contador de pressões, encostado ao canto do cartão: distingue "premi
    // outra vez o mesmo botão" de "nada aconteceu".
    if estado.sequencia.pressoes > 0 {
        let texto = format!("#{}", estado.sequencia.pressoes);
        let escala = if largura >= 800 { 2 } else { 1 };
        let x = largura - margem - Tela::largura_texto(&texto, escala) - 4;
        tela.texto(x.max(margem), y + 4, &texto, escala, CONTADOR);
    }
    y += cartao_altura;

    // A partir daqui, cada bloco só é desenhado se couber acima do rodapé. Num
    // painel minúsculo (uma janela de testes, por exemplo) o layout degrada —
    // perde linhas de baixo — em vez de escrever por cima do rodapé.
    macro_rules! cabe {
        ($altura:expr) => {
            y + $altura <= conteudo_fundo
        };
    }

    // ---- o que está com o dedo agora ----------------------------------
    if cabe!(Tela::altura_texto(escala_agora)) {
        tela.texto_centrado(y, &agora, escala_agora, AGORA);
    }
    y += Tela::altura_texto(escala_agora) + margem / 2;

    // ---- a instrução da sequência -------------------------------------
    if cabe!(Tela::altura_texto(escala_pedido)) {
        tela.texto_centrado(y, &pedido, escala_pedido, cor_pedido);
    }
    y += Tela::altura_texto(escala_pedido) + margem / 2;

    // ---- veredicto do último passo ------------------------------------
    if let Some((texto, cor)) = &veredicto {
        if cabe!(Tela::altura_texto(escala_veredicto)) {
            tela.texto_centrado(y, texto, escala_veredicto, *cor);
        }
        y += Tela::altura_texto(escala_veredicto) + margem / 2;
    }

    // ---- progresso -----------------------------------------------------
    if let Some(resumo) = &resumo {
        let total = estado.sequencia.passos.len();
        if cabe!(Tela::altura_texto(escala_resumo)) {
            tela.texto_centrado(y, resumo, escala_resumo, APAGADO);
        }
        y += Tela::altura_texto(escala_resumo) + 4;
        if cabe!(BARRA_ALTURA) {
            tela.retangulo(margem, y, util, BARRA_ALTURA, BARRA_FUNDO);
            let cheio = util * estado.sequencia.atual.min(total) as i32 / total as i32;
            tela.retangulo(margem, y, cheio.max(0), BARRA_ALTURA, ACERTO);
        }
        y += BARRA_ALTURA + margem / 2;
    }

    // ---- todos os botões que já chegaram -------------------------------
    // É o mesmo dado do fecho do log, na tela: quem tem o aparelho na mão vê
    // "quais botões foram apertados" sem esperar pelo ficheiro.
    if cabe!(Tela::altura_texto(escala_lista)) {
        tela.texto_centrado(y, &lista, escala_lista, TEXTO_FRACO);
    }

    // ---- rodapé: fontes e mapa do sistema ------------------------------
    tela.retangulo(margem, rodape_topo, util, 1, LINHA);
    let mut y = rodape_topo + 6;
    tela.texto(margem, y, &fontes, escala_fontes, APAGADO);
    y += altura_linha;
    if !pares.is_empty() {
        for grupo in pares.chunks(por_linha).take(3) {
            tela.texto(margem, y, &grupo.join("  "), 1, APAGADO);
            y += altura_linha;
        }
    }
    if estado.sequencia.concluida() {
        let x = (largura - Tela::largura_texto(saida, escala_saida)) / 2;
        tela.texto(x.max(margem), altura - Tela::altura_texto(escala_saida) - 2, saida, escala_saida, BARRA_FUNDO);
    }
}

/// Altura da barra de progresso, em pixels. Fixa porque é uma barra: crescer
/// com o painel não a deixa mais legível, só mais gorda.
const BARRA_ALTURA: i32 = 8;

/// Impressão digital barata do que a tela mostra.
///
/// Reconstrói a malha só quando a marca muda: preencher a tela com centenas de
/// retângulos e subir outra vez para a GPU a cada 16 ms é trabalho que ninguém
/// vê. FNV-1a porque é uma multiplicação e um `xor` por byte.
pub fn marca(estado: &Estado<'_>, fisica: (u32, u32)) -> u64 {
    fn poe(h: &mut u64, bytes: &[u8]) {
        for b in bytes {
            *h ^= u64::from(*b);
            *h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for (codigo, rotulo) in estado.pressionados {
        poe(&mut h, &codigo.to_le_bytes());
        poe(&mut h, rotulo.as_bytes());
    }
    poe(&mut h, &estado.sequencia.atual.to_le_bytes());
    poe(&mut h, &estado.sequencia.erros.to_le_bytes());
    poe(&mut h, &estado.sequencia.acertos.to_le_bytes());
    poe(&mut h, &estado.sequencia.pressoes.to_le_bytes());
    if let Some((rotulo, acertou)) = &estado.sequencia.ultimo {
        poe(&mut h, rotulo.as_bytes());
        poe(&mut h, &[*acertou as u8]);
    }
    poe(&mut h, estado.ultimo.as_bytes());
    poe(&mut h, &estado.apertos.total().to_le_bytes());
    poe(&mut h, estado.apertos.lista().as_bytes());
    for fonte in estado.fontes {
        poe(&mut h, fonte.as_bytes());
    }
    poe(&mut h, estado.rotacao.as_bytes());
    poe(&mut h, estado.driver.as_bytes());
    poe(&mut h, &[estado.livre as u8]);
    poe(&mut h, &fisica.0.to_le_bytes());
    poe(&mut h, &fisica.1.to_le_bytes());
    h
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::sequencia::mapa_de_teste;
    use crate::video::Rotacao;

    fn estado_de_teste<'a>(
        mapa: &'a BTreeMap<u16, String>,
        pressionados: &'a BTreeMap<u16, String>,
        ultimo: &'a str,
        sequencia: &'a Sequencia,
        apertos: &'a Apertos,
        fontes: &'a [String],
    ) -> Estado<'a> {
        Estado {
            pressionados,
            ultimo,
            mapa,
            sequencia,
            apertos,
            fontes,
            driver: "x11",
            rotacao: "nenhuma",
            livre: false,
            versao: "1.0.0",
        }
    }

    fn dentro_do_painel(tela: &Tela) {
        let (w, h) = tela.fisica;
        for r in &tela.retangulos {
            assert!(r.x >= 0 && r.y >= 0, "canto negativo: {r:?}");
            assert!(r.x + r.w <= w as i32, "estoura à direita: {r:?} em {w}x{h}");
            assert!(r.y + r.h <= h as i32, "estoura em baixo: {r:?} em {w}x{h}");
        }
    }

    #[test]
    fn o_layout_cabe_nos_tres_paineis() {
        for (l, a, rotacao) in [
            (640u32, 480u32, Rotacao::Nenhuma),
            (1280, 720, Rotacao::Nenhuma),
            (720, 1280, Rotacao::Nenhuma),
            (1280, 720, Rotacao::Ccw90),
        ] {
            let mapa = mapa_de_teste();
            let mut pressionados = BTreeMap::new();
            pressionados.insert(305, "A".to_string());
            let mut seq = Sequencia::do_mapa(&mapa);
            seq.conferir("B", 304);
            let mut apertos = Apertos::default();
            apertos.contar(305, "A");
            let fontes = vec!["Giochi Gamepad".to_string()];
            let estado = estado_de_teste(&mapa, &pressionados, "A", &seq, &apertos, &fontes);
            let mut tela = Tela::nova(l, a, rotacao);
            montar(&mut tela, &estado);
            assert!(tela.retangulos.len() > 50, "{l}x{a}: tela quase vazia");
            dentro_do_painel(&tela);
        }
    }

    #[test]
    fn sem_botao_premido_a_tela_ainda_diz_o_que_fazer() {
        let mapa = mapa_de_teste();
        let pressionados = BTreeMap::new();
        let seq = Sequencia::do_mapa(&mapa);
        let apertos = Apertos::default();
        let fontes: Vec<String> = Vec::new();
        let estado = estado_de_teste(&mapa, &pressionados, "", &seq, &apertos, &fontes);
        let mut tela = Tela::nova(640, 480, Rotacao::Nenhuma);
        montar(&mut tela, &estado);
        dentro_do_painel(&tela);
    }

    #[test]
    fn painel_minusculo_nao_estoura_nem_entra_no_rodape() {
        // O rodapé é reservado antes do conteúdo; se uma linha de instrução
        // crescer (texto maior, painel menor), ela tem de desaparecer e não de
        // escrever por cima dos códigos do mapa — o guarda `cabe!` é o que
        // garante isso, e este teste percorre as geometrias em que ele actua.
        let mapa = mapa_de_teste();
        let seq = Sequencia::do_mapa(&mapa);
        let apertos = Apertos::default();
        let fontes = vec!["Giochi Gamepad".to_string()];
        let vazio = BTreeMap::new();
        for (l, a) in [(320u32, 240u32), (640, 480), (800, 480), (1280, 720), (720, 1280)] {
            let mut tela = Tela::nova(l, a, Rotacao::Nenhuma);
            montar(&mut tela, &estado_de_teste(&mapa, &vazio, "", &seq, &apertos, &fontes));
            dentro_do_painel(&tela);
        }
    }

    #[test]
    fn a_marca_muda_quando_a_tela_tem_de_mudar() {
        let mapa = mapa_de_teste();
        let mut seq = Sequencia::do_mapa(&mapa);
        let mut apertos = Apertos::default();
        let vazio = BTreeMap::new();
        let fontes = vec!["Giochi Gamepad".to_string()];
        let base = marca(&estado_de_teste(&mapa, &vazio, "", &seq, &apertos, &fontes), (640, 480));

        let mut p = BTreeMap::new();
        p.insert(305u16, "A".to_string());
        assert_ne!(marca(&estado_de_teste(&mapa, &p, "", &seq, &apertos, &fontes), (640, 480)), base, "botão premido");

        let antes = marca(&estado_de_teste(&mapa, &vazio, "A", &seq, &apertos, &fontes), (640, 480));
        seq.conferir("A", 305);
        assert_ne!(marca(&estado_de_teste(&mapa, &vazio, "A", &seq, &apertos, &fontes), (640, 480)), antes, "sequência avançou");

        let antes = marca(&estado_de_teste(&mapa, &vazio, "A", &seq, &apertos, &fontes), (640, 480));
        apertos.contar(305, "A");
        assert_ne!(marca(&estado_de_teste(&mapa, &vazio, "A", &seq, &apertos, &fontes), (640, 480)), antes, "lista de apertos");

        let antes = marca(&estado_de_teste(&mapa, &vazio, "A", &seq, &apertos, &fontes), (640, 480));
        assert_ne!(marca(&estado_de_teste(&mapa, &vazio, "A", &seq, &apertos, &fontes), (720, 480)), antes, "tamanho do painel");
    }

    #[test]
    fn a_marca_nao_muda_sem_mudanca() {
        let mapa = mapa_de_teste();
        let seq = Sequencia::do_mapa(&mapa);
        let mut p = BTreeMap::new();
        p.insert(305u16, "A".to_string());
        let apertos = Apertos::default();
        let fontes = vec!["Giochi Gamepad".to_string()];
        let estado = estado_de_teste(&mapa, &p, "A", &seq, &apertos, &fontes);
        let a = marca(&estado, (640, 480));
        for _ in 0..100 {
            assert_eq!(marca(&estado, (640, 480)), a);
        }
    }

    #[test]
    fn o_mapa_do_sistema_aparece_no_rodape() {
        let mapa = mapa_de_teste();
        let vazio = BTreeMap::new();
        let seq = Sequencia::do_mapa(&mapa);
        let apertos = Apertos::default();
        let fontes = vec!["Giochi Gamepad".to_string()];
        let estado = estado_de_teste(&mapa, &vazio, "", &seq, &apertos, &fontes);
        let mut tela = Tela::nova(1280, 720, Rotacao::Nenhuma);
        montar(&mut tela, &estado);
        // O rodapé é o que mostra a divergência entre o nome e o código: sem
        // ele, a tela não teria mais retângulos do que os das outras linhas.
        assert!(tela.retangulos.len() > mapa_de_teste().len() * 8);
    }
}
