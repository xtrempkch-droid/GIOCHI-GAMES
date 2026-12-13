//! A corrida: voltas, posição, tempo, vitória e derrota.
//!
//! ## Por que a corrida é um tipo, e não variáveis soltas no laço
//!
//! "Quem está em primeiro?" depende de quatro progressos, "acabou?" depende de
//! voltas **e** de tempo, e "venceu?" depende da ordem em que os carros
//! terminaram. Espalhar isso pelo laço de desenho produziria três verdades
//! parecidas e uma delas ficaria errada — foi assim que o carrossel do launcher
//! saiu de sincronia com o foco.
//!
//! Aqui é um tipo só, sem SDL e sem renderização, com teste para cada regra.

use crate::carro::{Carro, Entrada, Evento as EventoCarro, VEL_MAX};
use crate::i18n::{texto, Chave, Idioma};
use crate::pista::Ponto;
use crate::drift::Drift;
use crate::ia::Adversario;
use crate::pista::Pista;

/// Voltas padrão de uma corrida.
pub const VOLTAS: u32 = 2;
/// Tempo limite padrão, em segundos.
pub const TEMPO_LIMITE: f32 = 130.0;
/// Duração da contagem regressiva antes da largada.
pub const CONTAGEM: f32 = 3.0;

/// Em que tela o jogo está.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fase {
    /// Tela inicial: título, controles e "Jogar".
    Titulo,
    /// Correndo (inclui a contagem regressiva).
    Correndo,
    /// Tela de resultado.
    Resultado,
}

/// Como a corrida terminou.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Desfecho {
    /// Primeiro lugar.
    Vitoria,
    /// Terminou, mas não em primeiro.
    ChegouDepois,
    /// O tempo limite acabou antes da última volta.
    TempoEsgotado,
}

impl Desfecho {
    /// Texto do resultado, no idioma da interface.
    pub fn titulo(self, idioma: Idioma) -> &'static str {
        let chave = match self {
            Self::Vitoria => Chave::DesfechoVitoria,
            Self::ChegouDepois => Chave::DesfechoDerrota,
            Self::TempoEsgotado => Chave::DesfechoTempo,
        };
        texto(idioma, chave)
    }
}

/// Avisos da corrida para o som e para os efeitos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evento {
    /// Nada neste passo.
    Nada,
    /// Bateu (borda ou obstáculo).
    Bateu,
    /// Começou a derrapar.
    IniciouDrift,
    /// Fechou um drift e garantiu os pontos.
    TerminouDrift,
    /// Decolou de uma rampa.
    Decolou,
    /// Voltou ao chão depois de um salto.
    Aterrissou,
    /// Completou uma volta.
    Volta,
    /// Cruzou a linha final.
    Terminou,
}

/// Estado completo de uma partida.
#[derive(Debug, Clone)]
pub struct Corrida {
    /// Mapa em disputa: define voltas, tempo limite e o cenário desenhado.
    pub mapa: &'static crate::mapa::Mapa,
    /// Pista.
    pub pista: Pista,
    /// Carro do jogador.
    pub carro: Carro,
    /// Adversários.
    pub adversarios: Vec<Adversario>,
    /// Dificuldade em vigor.
    pub dificuldade: crate::dificuldade::Dificuldade,
    /// Pontuação de drift.
    pub drift: Drift,
    /// Tela atual.
    pub fase: Fase,
    /// Volta atual (1-based; passa de `total_voltas` ao terminar).
    pub volta: u32,
    /// Voltas necessárias para vencer.
    pub total_voltas: u32,
    /// Tempo decorrido desde a largada, em segundos.
    pub tempo: f32,
    /// Tempo limite, em segundos.
    pub tempo_limite: f32,
    /// Segundos restantes de contagem regressiva (0 = largou).
    pub contagem: f32,
    /// Posição do jogador (1 = primeiro).
    pub posicao: usize,
    /// Desfecho, quando a corrida terminou.
    pub desfecho: Option<Desfecho>,
    /// Posição do carro no quadro anterior.
    ///
    /// O progresso é medido pelo **deslocamento real projetado na pista**, não
    /// pela diferença de `s`. Duas tentativas anteriores falharam:
    ///
    /// 1. limiar no `s` (`s_anterior > 0,6·L && s < 0,4·L`) — oscilava perto da
    ///    linha e creditava volta com o carro parado;
    /// 2. acumular `ds` do `s` com correção de volta — funcionava, mas o
    ///    `localizar` troca de referência quando o carro voa por cima do miolo
    ///    de uma curva (medido: 96 m num quadro), e projetar o deslocamento
    ///    real é imune a isso por construção.
    pos_anterior: Ponto,
    /// Metros percorridos desde a linha de largada.
    ///
    /// **Negativo antes de cruzar a linha**, porque a grade põe o jogador
    /// atrás dela. Cresce por `ds` com correção de volta, nunca por `s` cru.
    ///
    /// A primeira versão detectava a passagem comparando `s` com frações do
    /// comprimento (`s_anterior > 0,6·L && s < 0,4·L`). Num circuito fechado
    /// isso não é confiável: perto da linha o último trecho passa
    /// geometricamente ao lado do primeiro e o `localizar` oscila entre ~0 e
    /// ~L a cada passo. Na avenida o defeito creditava uma volta no primeiro
    /// metro; na descida da Boavista, uma volta em 1,1 s com o carro a 14 km/h.
    /// Acumular `ds` e derivar a volta de `progresso / L` sobrevive à oscilação,
    /// porque o erro fica em ±poucos metros em torno da linha e **não acumula**.
    progresso: f32,
}

impl Corrida {
    /// `true` quando a corrida acabou e o resultado já está decidido.
    pub fn terminou(&self) -> bool {
        self.desfecho.is_some()
    }
}

impl Corrida {
    /// Partida nova no mapa padrão, parada na tela de título.
    pub fn nova() -> Self {
        Self::com_mapa(crate::mapa::PADRAO)
    }

    /// Partida nova num mapa, com as voltas e o tempo limite **dele**.
    ///
    /// Voltas e tempo vivem no mapa e não em constantes globais: um circuito de
    /// serra de 1,1 km com duas voltas em 150 s seria impossível, e a diferença
    /// tem de estar onde o mapa está declarado.
    pub fn com_mapa(mapa: &'static crate::mapa::Mapa) -> Self {
        Self::com_mapa_e_config(mapa, mapa.voltas, mapa.tempo_limite)
    }

    /// Partida nova num mapa, com uma dificuldade escolhida.
    pub fn com_mapa_e_dificuldade(
        mapa: &'static crate::mapa::Mapa,
        dificuldade: crate::dificuldade::Dificuldade,
    ) -> Self {
        let mut corrida = Self::com_mapa(mapa);
        corrida.definir_dificuldade(dificuldade);
        corrida
    }

    /// Partida nova com número de voltas e tempo limite escolhidos (teste).
    pub fn com_config(voltas: u32, tempo_limite: f32) -> Self {
        Self::com_mapa_e_config(crate::mapa::PADRAO, voltas, tempo_limite)
    }

    /// Partida nova num mapa, com voltas e tempo escolhidos (teste).
    pub fn com_mapa_e_config(
        mapa: &'static crate::mapa::Mapa,
        voltas: u32,
        tempo_limite: f32,
    ) -> Self {
        let pista = mapa.pista();
        let mut carro = Carro::novo(Ponto::ZERO, 0.0);
        // Três metros **atrás** da linha, e não em `s = 0`.
        //
        // `s = 0` com deslocamento lateral é ambíguo: o `localizar` do primeiro
        // passo procura a amostra mais próxima e pode devolver o *fim* da pista
        // (962,00 em vez de 0,00 na avenida), porque o último trecho passa
        // geometricamente ao lado do primeiro. Medido: o carro parado na
        // largada já reportava `s=961,99`.
        let largada_s = (pista.comprimento() - 3.0).max(0.0);
        carro.posicionar(&pista, largada_s, -3.0);
        // ... mas o **rumo** vem do outro lado da linha.
        //
        // `posicionar` põe o carro na direção do trecho onde ele está — que é o
        // de fechamento da volta. Num mapa cujo laço chega à linha fazendo um
        // grampo, esse trecho aponta para o lado oposto do que a corrida segue,
        // e o jogador começava olhando para trás. No `porto` isso era exatamente
        // 180° (medido: cos = −1,000), e o sintoma era "o carro do player está
        // de ré".
        //
        // A largada é 3 m antes da linha; o que o jogador vai dirigir é o que
        // vem **depois** dela. É essa direção que o carro tem de encarar.
        let rumo = pista.direcao_em(3.0);
        carro.angulo = rumo.x.atan2(rumo.z);

        // Largada em grade: o jogador atrás, três adversários à frente e ao
        // lado. A vantagem é de metros, não de uma volta.
        //
        // Eles já nasceram **antes** da linha (`comprimento - 8`), e isso
        // creditava uma volta inteira a quem andasse 8 m: `progresso` soma
        // `(volta-1)·comprimento + s`, e a volta ia a 2 no primeiro metro.
        // Medido: a IA aparecia 400 m à frente com a mesma velocidade do
        // jogador, e o piloto artificial — que fecha a volta em 25 s — perdia
        // sempre. Nascer depois da linha é o que faz a conta do progresso
        // significar o que ela diz.
        let adversarios = vec![
            Adversario::novo("VULTO", 18.0, 0.93, 0.0, 1),
            Adversario::novo("BRASA", 11.0, 0.89, 2.1, 2),
            Adversario::novo("TURBO", 4.0, 0.85, 4.3, 3),
        ];

        let carro_s = carro.s;
        let carro_pos = carro.pos;
        let comprimento = pista.comprimento();
        let mut corrida = Self {
            mapa,
            dificuldade: crate::dificuldade::Dificuldade::default(),
            pista,
            carro,
            adversarios,
            drift: Drift::novo(),
            fase: Fase::Titulo,
            volta: 1,
            total_voltas: voltas.max(1),
            tempo: 0.0,
            tempo_limite,
            contagem: CONTAGEM,
            posicao: 1,
            desfecho: None,
            pos_anterior: carro_pos,
            progresso: -(comprimento - carro_s),
        };
        corrida.reposicionar_adversarios();
        corrida
    }

    /// Volta o jogo para a tela de título.
    pub fn titulo(&mut self) {
        self.fase = Fase::Titulo;
    }

    /// Começa a corrida (botão "Jogar").
    pub fn comecar(&mut self) {
        self.reiniciar();
        self.fase = Fase::Correndo;
    }

    /// Aplica uma dificuldade: fator da IA e limitador do carro do jogador.
    ///
    /// As duas coisas juntas e num método só porque **uma sozinha mente**: baixar
    /// o teto do jogador sem nada mais faria o velocímetro prometer o que o carro
    /// não entrega, e subir a IA sem tocar no jogador deixaria a corrida mais
    /// difícil sem que ele soubesse por quê. O `--dificuldade` e o menu chamam
    /// este método, e mais nada escreve nos dois fatores.
    pub fn definir_dificuldade(&mut self, dificuldade: crate::dificuldade::Dificuldade) {
        self.dificuldade = dificuldade;
        self.carro.limitador = dificuldade.fator_jogador();
        for adversario in &mut self.adversarios {
            adversario.definir_fator(dificuldade.fator_ia());
        }
    }

    /// Reinicia a corrida mantendo o número de voltas e o tempo limite.
    pub fn reiniciar(&mut self) {
        let largada_s = (self.pista.comprimento() - 3.0).max(0.0);
        self.carro.posicionar(&self.pista, largada_s, -3.0);
        let rumo = self.pista.direcao_em(3.0);
        self.carro.angulo = rumo.x.atan2(rumo.z);
        self.carro.nitro = 100.0;
        self.drift.reiniciar();
        self.volta = 1;
        self.tempo = 0.0;
        self.contagem = CONTAGEM;
        self.posicao = 1;
        self.desfecho = None;
        self.pos_anterior = self.carro.pos;
        // O `localizar` pode ter devolvido o *fim* da pista (o último trecho
        // passa ao lado do primeiro); o progresso tem de refletir "3 m atrás
        // da linha", não o valor cru.
        self.progresso = -3.0;
        self.reposicionar_adversarios();
        self.fase = Fase::Correndo;
    }

    fn reposicionar_adversarios(&mut self) {
        for (i, adversario) in self.adversarios.iter_mut().enumerate() {
            adversario.volta = 1;
            // Depois da linha, nunca antes: ver o comentário da grade.
            adversario.s = 18.0 - i as f32 * 7.0;
            adversario.lateral = if i % 2 == 0 { 3.0 } else { -3.0 };
            adversario.velocidade = 0.0;
        }
    }

    /// `true` depois de o carro cruzar a linha de largada pela primeira vez.
    pub fn largou(&self) -> bool {
        self.progresso >= 0.0
    }

    /// Progresso do jogador, em metros desde a linha de largada.
    ///
    /// Enquanto a linha não foi cruzada o jogador está **atrás** dela, e o
    /// progresso é negativo: é o que o faz largar em último, atrás dos três
    /// adversários que nascem de 4 a 18 m depois da linha. Sem isto o `s`
    /// valia `comprimento - 3` e o jogador aparecia ~950 m à frente no primeiro
    /// quadro — o mesmo erro que já tinha sido corrigido do lado da IA.
    pub fn progresso_jogador(&self) -> f32 {
        self.progresso
    }

    /// Coloca o carro em `s` **como se tivesse chegado até ali**.
    ///
    /// Diferente de `carro.posicionar`, que só move o carro: aqui o progresso e
    /// o `s` anterior acompanham. Sem isso o primeiro passo depois de um
    /// reposicionamento calcula um `ds` de quase uma volta e o contador de
    /// voltas dispara — foi exatamente o que o teste do salto pegou.
    ///
    /// A volta atual é preservada: quem está em `s = 100` na volta 2 continua na
    /// volta 2.
    pub fn reposicionar_em(&mut self, s: f32) {
        self.carro.posicionar(&self.pista, s, 0.0);
        self.pos_anterior = self.carro.pos;
        let voltas = self.volta.saturating_sub(1) as f32;
        self.progresso = voltas * self.pista.comprimento() + self.carro.s;
    }

    /// Declara a largada como cruzada, sem mexer no carro.
    ///
    /// Existe para o diagnóstico `--em`, que posiciona o carro no meio da volta:
    /// sem isto o progresso ficaria negativo e a volta voltaria a 1 no primeiro
    /// passo, porque a contagem vem do progresso acumulado.
    pub fn marcar_largou(&mut self) {
        if self.progresso < 0.0 {
            self.progresso += self.pista.comprimento();
        }
    }

    /// Sincroniza o progresso com o valor que o host manda (cliente LAN).
    ///
    /// No cliente o `passo` não roda — a posição vem do snapshot —, então o
    /// `progresso` ficaria congelado no valor da grade para sempre e
    /// `largou()` responderia `false` mesmo com o carro 300 m adiante. O
    /// ranking não depende disto (vem no `Estado`), mas o diagnóstico `--json`
    /// e o `gap` dependem, e um número que mente esconde o próximo bug.
    pub fn sincronizar_progresso(&mut self, progresso: f32) {
        if progresso.is_finite() {
            self.progresso = progresso;
        }
    }

    /// Posição do jogador na corrida, recalculada.
    pub fn calcular_posicao(&mut self) {
        let meu = self.progresso_jogador();
        let atras_de_mim = self
            .adversarios
            .iter()
            .filter(|a| a.progresso(&self.pista) > meu)
            .count();
        self.posicao = atras_de_mim + 1;
    }

    /// Avança a corrida um passo.
    pub fn passo(&mut self, entrada: &Entrada, dt: f32) -> Evento {
        let dt = dt.clamp(0.0, 0.05);
        if dt <= 0.0 || self.fase != Fase::Correndo {
            return Evento::Nada;
        }

        // Contagem regressiva: os carros ainda não andam, e o tempo não corre.
        // Isso é o que dá a largada justa — sem ela o jogador sairia depois de
        // os adversários já estarem em movimento, porque ele é quem aperta o
        // botão.
        if self.contagem > 0.0 {
            self.contagem = (self.contagem - dt).max(0.0);
            return Evento::Nada;
        }

        self.tempo += dt;

        let evento_carro = self.carro.passo(entrada, &self.pista, dt);
        self.drift
            .passo(self.carro.derrapando, self.carro.velocidade, self.carro.derrapagem, dt);

        let mut evento = match evento_carro {
            EventoCarro::Bateu => {
                self.drift.colidir();
                Evento::Bateu
            }
            EventoCarro::IniciouDrift => Evento::IniciouDrift,
            EventoCarro::TerminouDrift => Evento::TerminouDrift,
            EventoCarro::Decolou => Evento::Decolou,
            EventoCarro::Aterrissou => Evento::Aterrissou,
            EventoCarro::Nada => Evento::Nada,
        };

        // Passagem da linha pelo **progresso acumulado**, não por limiar no `s`.
        //
        // `s` sozinho não serve num circuito fechado: perto da linha o último
        // trecho passa geometricamente ao lado do primeiro, e o `localizar`
        // oscila entre ~0 e ~comprimento a cada passo. Era isso que fazia a
        // avenida creditar uma volta no primeiro metro e a Boavista creditar
        // uma em 1,1 s, com o carro a 14 km/h (medido em 09/11/2026).
        //
        // `ds` com correção de volta transforma o salto em deslocamento
        // pequeno: a oscilação vira +3 e −3 alternados, que não acumulam.
        let comprimento = self.pista.comprimento();
        let s = self.carro.s;

        // Progresso = deslocamento real **projetado na direção da pista**.
        //
        // Projeção e não módulo: numa curva o carro anda em arco, e o que
        // interessa é quanto ele avançou ao longo da pista. Projeção e não
        // diferença de `s`: o `localizar` troca de referência quando o carro
        // voa por cima do miolo de uma curva, e um salto de 96 m num quadro
        // somaria 96 m de progresso que ninguém percorreu.
        let direcao_pista = self.pista.direcao_em(s);
        let deslocamento = self.carro.pos.menos(self.pos_anterior);
        let ds = deslocamento.x * direcao_pista.x + deslocamento.z * direcao_pista.z;
        self.pos_anterior = self.carro.pos;
        self.progresso += ds;

        // A volta vem do progresso: 0 m é a linha, `comprimento` fecha a
        // primeira, e a corrida começa em `volta 1`. Antes da largada o
        // progresso é negativo e a conta dá 0 — o `max(1)` segura.
        let volta = ((self.progresso / comprimento).floor() as i64 + 1).max(1) as u32;
        if volta > self.volta {
            self.volta = volta;
            if self.volta > self.total_voltas {
                self.terminar(Desfecho::Vitoria, Evento::Terminou);
                return Evento::Terminou;
            }
            if evento == Evento::Nada {
                evento = Evento::Volta;
            }
        }

        for adversario in self.adversarios.iter_mut() {
            adversario.passo(&self.pista, dt);
        }

        self.calcular_posicao();

        // Derrota por tempo: só conta se ainda não terminou.
        if self.tempo >= self.tempo_limite && self.desfecho.is_none() {
            self.terminar(Desfecho::TempoEsgotado, Evento::Terminou);
            return Evento::Terminou;
        }

        evento
    }

    /// Encerra a corrida com o desfecho calculado.
    ///
    /// A posição final não é a do quadro: quem já cruzou a linha conta como à
    /// frente, mesmo que o `s` dele tenha voltado a zero. Sem isso, cruzar a
    /// linha em primeiro e ver "3º" no resultado seria o padrão.
    fn terminar(&mut self, candidato: Desfecho, _evento: Evento) {
        let total = self.total_voltas as f32 * self.pista.comprimento();
        let ja_terminaram = self
            .adversarios
            .iter()
            .filter(|a| a.progresso(&self.pista) >= total)
            .count();
        // O jogador acabou de cruzar; entre os que terminaram, ele é o último.
        let posicao_final = ja_terminaram + 1;

        self.desfecho = Some(match candidato {
            Desfecho::TempoEsgotado => Desfecho::TempoEsgotado,
            _ if posicao_final == 1 => Desfecho::Vitoria,
            _ => Desfecho::ChegouDepois,
        });
        self.posicao = posicao_final;
        self.fase = Fase::Resultado;
    }

    /// Segundos restantes do tempo limite (0 quando estourou).
    pub fn tempo_restante(&self) -> f32 {
        (self.tempo_limite - self.tempo).max(0.0)
    }

    /// Velocidade máxima usada como referência de barra no HUD.
    pub fn velocidade_referencia(&self) -> f32 {
        VEL_MAX
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn dirigir(corrida: &mut Corrida, segundos: f32, entrada: Entrada) {
        let dt = 1.0 / 75.0;
        for _ in 0..(segundos / dt).round() as u32 {
            corrida.passo(&entrada, dt);
        }
    }

    /// Piloto artificial: mira um ponto à frente na pista e freia no que vem.
    ///
    /// Serve para provar que a corrida **termina e é ganhável** sem depender de
    /// perícia humana. Ele não é um jogador bom — é um jogador competente: se
    /// nem ele vence, a corrida está desbalanceada.
    fn piloto_automatico(corrida: &mut Corrida, segundos: f32) {
        let dt = 1.0 / 75.0;
        let passos = (segundos / dt).round() as u32;
        let pista = corrida.pista.clone();
        for _ in 0..passos {
            let s = corrida.carro.s;
            // Ponto de mira: à frente, e não a direção no `s` atual. Mirar no
            // próprio `s` faz o carro sempre atrasado em relação à curva e ele
            // sai pela borda de fora.
            let alvo = pista.ponto_em(s + 14.0);
            let direcao = alvo.menos(corrida.carro.pos);
            let angulo_alvo = direcao.x.atan2(direcao.z);
            let mut erro = angulo_alvo - corrida.carro.angulo;
            while erro > std::f32::consts::PI {
                erro -= std::f32::consts::TAU;
            }
            while erro < -std::f32::consts::PI {
                erro += std::f32::consts::TAU;
            }

            // Curvatura em 45 m de antecedência: é o que decide soltar o
            // acelerador antes da curva em vez de dentro dela.
            let aqui = pista.direcao_em(s + 8.0);
            let frente = pista.direcao_em(s + 53.0);
            let curva = aqui.ponto(frente).clamp(-1.0, 1.0).acos();
            let rapido = corrida.carro.velocidade > 1.0;

            let (acelerar, frear) = if curva > 0.85 && corrida.carro.velocidade > 26.0 {
                (0.0, 1.0)
            } else if curva > 0.55 && corrida.carro.velocidade > 34.0 {
                (0.15, 0.0)
            } else if rapido && corrida.carro.velocidade < 40.0 {
                (1.0, 0.0)
            } else {
                (1.0, 0.0)
            };

            let entrada = Entrada {
                acelerar,
                frear,
                virar: (erro * 3.2).clamp(-1.0, 1.0),
                ..Entrada::PARADA
            };
            corrida.passo(&entrada, dt);
            if corrida.fase == Fase::Resultado {
                return;
            }
        }
    }

    #[test]
    fn comeca_no_titulo_e_nao_anda_antes_de_jogar() {
        let mut c = Corrida::nova();
        assert_eq!(c.fase, Fase::Titulo);
        let antes = c.carro.pos;
        c.passo(&Entrada::acelerando(), 1.0 / 75.0);
        assert_eq!(c.carro.pos, antes, "o carro andou na tela de título");
        assert_eq!(c.tempo, 0.0);
    }

    #[test]
    fn a_contagem_segura_os_carros() {
        let mut c = Corrida::nova();
        c.comecar();
        assert!((c.contagem - CONTAGEM).abs() < 0.01);
        dirigir(&mut c, 1.0, Entrada::acelerando());
        assert!(
            c.carro.velocidade < 0.5,
            "andou durante a contagem: {:.2} m/s",
            c.carro.velocidade
        );
        assert_eq!(c.tempo, 0.0, "o cronômetro não pode correr na contagem");
        dirigir(&mut c, CONTAGEM, Entrada::acelerando());
        assert!(c.carro.velocidade > 1.0, "não largou depois da contagem");
    }

    #[test]
    fn o_jogador_completa_duas_voltas_e_vence() {
        let mut c = Corrida::nova();
        c.comecar();
        dirigir(&mut c, CONTAGEM + 0.1, Entrada::PARADA);
        piloto_automatico(&mut c, 120.0);
        assert_eq!(c.fase, Fase::Resultado, "a corrida não terminou em 2 min");
        assert_eq!(
            c.desfecho,
            Some(Desfecho::Vitoria),
            "terminou em {:?} na posição {} com tempo {:.1}",
            c.desfecho,
            c.posicao,
            c.tempo
        );
    }

    #[test]
    fn o_tempo_limite_derruba_quem_nao_termina() {
        let mut c = Corrida::com_config(2, 6.0);
        c.comecar();
        dirigir(&mut c, CONTAGEM + 7.0, Entrada::PARADA);
        assert_eq!(c.desfecho, Some(Desfecho::TempoEsgotado));
        assert_eq!(c.fase, Fase::Resultado);
    }

    /// Põe o carro 3 m antes da linha e o empurra para depois dela: é a largada.
    fn cruzar_a_linha(c: &mut Corrida) {
        let antes = c.pista.comprimento() - 3.0;
        c.carro.posicionar(&c.pista, antes, 0.0);
        c.pos_anterior = c.carro.pos;
        c.progresso = -3.0;
        piloto_automatico(c, 1.0);
    }

    #[test]
    fn a_primeira_passagem_pela_linha_e_a_largada_e_nao_uma_volta() {
        // Este teste afirmava o contrário, e era ele que fixava o defeito: a
        // grade de largada fica **atrás** da linha, então a primeira passagem
        // é o começo da corrida. Contá-la fazia `2 voltas` terminar em uma.
        let mut c = Corrida::nova();
        c.comecar();
        c.contagem = 0.0;
        assert_eq!(c.volta, 1);
        cruzar_a_linha(&mut c);
        assert!(c.largou(), "a passagem não marcou a largada; s={:.1}", c.carro.s);
        assert_eq!(c.volta, 1, "a largada não pode virar volta 2");
    }

    #[test]
    fn a_volta_e_contada_na_segunda_passagem() {
        // Três voltas de margem: com duas o piloto fecharia a corrida dentro da
        // janela medida e a asserção leria `volta 3` (o valor de término).
        let mut c = Corrida::com_config(3, 300.0);
        c.comecar();
        c.contagem = 0.0;
        cruzar_a_linha(&mut c); // largada
        assert_eq!(c.volta, 1);
        // Uma volta inteira dirigida, sem reposicionar o carro: é o caminho de
        // verdade, e o que pega o salto do `localizar` perto da linha — que
        // reposicionar esconde. Dirige até a volta mudar em vez de fixar um
        // tempo: o piloto faz ~962 m em 16 a 19 s, e um número mágico aqui
        // quebraria ao primeiro ajuste de aceleração.
        let mut segundos = 0.0;
        while c.volta == 1 && segundos < 40.0 {
            piloto_automatico(&mut c, 0.5);
            segundos += 0.5;
        }
        assert_eq!(
            c.volta,
            2,
            "rodou {segundos} s e não completou a volta; progresso {:.1}",
            c.progresso_jogador()
        );
    }

    #[test]
    fn o_localizador_oscilar_perto_da_linha_nao_credita_volta() {
        // O defeito medido na descida da Boavista em 09/11/2026: perto da linha
        // o `localizar` alterna entre ~0 e ~comprimento, porque o último trecho
        // passa geometricamente ao lado do primeiro. Com a detecção por limiar
        // no `s`, o par (1309, 0.2) creditava uma volta com o carro a 14 km/h.
        //
        // Aqui o `s` é forçado a oscilar exatamente como o aparelho fazia, e o
        // progresso não pode andar mais que o carro andou de verdade.
        let mut c = Corrida::nova();
        c.comecar();
        c.contagem = 0.0;
        let comprimento = c.pista.comprimento();
        let mut progresso_antes = c.progresso_jogador();
        for _ in 0..200 {
            for alvo in [comprimento - 0.7, 0.2] {
                c.carro.posicionar(&c.pista, alvo, -2.0);
                c.passo(&Entrada::PARADA, 1.0 / 75.0);
            }
            let agora = c.progresso_jogador();
            // Cada par oscila ±alguns metros em torno da linha; o que não pode
            // acontecer é o progresso saltar uma volta.
            assert!(
                (agora - progresso_antes).abs() < 20.0,
                "o progresso andou {:.1} m num par de quadros oscilantes",
                agora - progresso_antes
            );
            progresso_antes = agora;
        }
        assert_eq!(c.volta, 1, "oscilação na linha virou volta");
    }

    #[test]
    fn largar_nao_credita_volta_nem_adia_a_corrida() {
        // O sintoma relatado: no primeiro segundo de corrida o contador já
        // dizia 2/2. Medido antes da correção: `--passos 250 --piloto` dava
        // `volta=2` com o carro a 0,5 m/s.
        let mut c = Corrida::nova();
        c.comecar();
        dirigir(&mut c, CONTAGEM + 4.0, Entrada::acelerando());
        assert_eq!(c.volta, 1, "volta {} no primeiro segundo", c.volta);
        assert!(c.largou(), "o carro andou 4 s e não cruzou a linha?");
    }

    #[test]
    fn na_largada_o_jogador_esta_atras_dos_adversarios_no_progresso() {
        // A grade é uma grade: o jogador larga em último, atrás dos três. Com o
        // `s` valendo `comprimento - 3` e sem o `largou`, o progresso do
        // jogador era ~950 m **maior** que o dos adversários no primeiro
        // quadro, e a posição vinha 1 sem ele ter andado nada.
        let c = Corrida::nova();
        let meu = c.progresso_jogador();
        assert!(meu < 0.0, "o jogador larga atrás da linha: progresso {meu:.1}");
        for a in &c.adversarios {
            assert!(
                a.progresso(&c.pista) > meu,
                "adversário em {:.1} m não está à frente de {meu:.1}",
                a.progresso(&c.pista)
            );
        }
        let mut c = c;
        c.calcular_posicao();
        assert_eq!(c.posicao, 4, "três à frente = quarto");
    }

    #[test]
    fn reiniciar_devolve_tudo_ao_comeco() {
        let mut c = Corrida::nova();
        c.comecar();
        dirigir(&mut c, CONTAGEM + 5.0, Entrada::acelerando());
        assert!(c.carro.velocidade > 1.0);
        let pontos_antes = c.drift.total();
        c.reiniciar();
        assert_eq!(c.volta, 1);
        assert_eq!(c.tempo, 0.0);
        assert_eq!(c.carro.velocidade, 0.0);
        assert_eq!(c.drift.total(), 0);
        let _ = pontos_antes;
        assert_eq!(c.fase, Fase::Correndo);
        assert_eq!(c.desfecho, None);
    }

    #[test]
    fn a_posicao_e_um_quando_o_jogador_esta_na_frente() {
        let mut c = Corrida::nova();
        c.comecar();
        c.contagem = 0.0;
        // Adversários parados no fim da volta, jogador adiantado.
        for a in c.adversarios.iter_mut() {
            a.s = 5.0;
            a.volta = 1;
        }
        // Meio de corrida: a largada já foi cruzada.
        c.carro.posicionar(&c.pista, 200.0, 0.0);
        c.pos_anterior = c.carro.pos;
        c.progresso = 200.0;
        c.calcular_posicao();
        assert_eq!(c.posicao, 1);
    }

    #[test]
    fn a_posicao_conta_quem_esta_a_frente() {
        let mut c = Corrida::nova();
        c.comecar();
        c.contagem = 0.0;
        c.carro.posicionar(&c.pista, 100.0, 0.0);
        c.pos_anterior = c.carro.pos;
        c.progresso = 100.0;
        for (i, a) in c.adversarios.iter_mut().enumerate() {
            a.s = 120.0 + i as f32 * 10.0;
            a.volta = 1;
        }
        c.calcular_posicao();
        assert_eq!(c.posicao, 4, "três à frente = quarto");
    }

    #[test]
    fn quem_ja_terminou_fica_a_frente_no_resultado() {
        let mut c = Corrida::com_config(1, 200.0);
        c.comecar();
        c.contagem = 0.0;
        // Um adversário já completou a volta.
        c.adversarios[0].volta = 2;
        c.adversarios[0].s = 1.0;
        // A largada já foi cruzada; esta é a passagem que fecha a volta.
        c.carro.posicionar(&c.pista, c.pista.comprimento() - 2.0, 0.0);
        c.pos_anterior = c.carro.pos;
        c.progresso = c.pista.comprimento() - 2.0;
        piloto_automatico(&mut c, 2.0);
        assert_eq!(c.fase, Fase::Resultado);
        assert_eq!(c.posicao, 2, "quem já cruzou tem de ficar à frente");
        assert_eq!(c.desfecho, Some(Desfecho::ChegouDepois));
    }

    #[test]
    fn o_tempo_restante_nunca_e_negativo() {
        let mut c = Corrida::com_config(2, 1.0);
        c.comecar();
        c.contagem = 0.0;
        dirigir(&mut c, 5.0, Entrada::PARADA);
        assert_eq!(c.tempo_restante(), 0.0);
    }

    #[test]
    fn tres_adversarios_na_pista() {
        let c = Corrida::nova();
        assert_eq!(c.adversarios.len(), 3, "o pedido era 2 ou 3 adversários");
        let nomes: Vec<&str> = c.adversarios.iter().map(|a| a.nome).collect();
        assert_eq!(nomes.len(), 3);
        for a in &c.adversarios {
            assert!(!a.nome.is_empty());
        }
    }

    #[test]
    fn a_dificuldade_mexe_na_ia_e_no_teto_do_jogador() {
        use crate::dificuldade::Dificuldade;
        let mut corrida = Corrida::com_mapa(&crate::mapa::AVENIDA);
        assert_eq!(corrida.carro.limitador, 1.0, "o padrão não limita ninguém");
        assert!(corrida.adversarios.iter().all(|a| a.fator == 1.0));

        corrida.definir_dificuldade(Dificuldade::Desafiante);
        assert_eq!(corrida.carro.teto(false), crate::carro::VEL_MAX * 0.95);
        assert_eq!(corrida.carro.teto(true), crate::carro::VEL_NITRO_MAX * 0.95);
        for a in &corrida.adversarios {
            assert_eq!(a.fator, Dificuldade::Desafiante.fator_ia());
        }

        // E voltar para o normal desfaz as duas coisas.
        corrida.definir_dificuldade(Dificuldade::Normal);
        assert_eq!(corrida.carro.teto(false), crate::carro::VEL_MAX);
        assert!(corrida.adversarios.iter().all(|a| a.fator == 1.0));
    }

    #[test]
    fn o_carro_do_desafiante_anda_menos_que_o_do_normal() {
        // A prova física, e não só a do campo: dois carros iguais, acelerando
        // do repouso pelo mesmo tempo, com o mesmo limitador de dificuldade.
        //
        // Na **reta de teste a 300 m**, não no circuito: as pontas da
        // Catmull-Rom curvam (é a lição registrada em `carro_na_reta`), e a
        // primeira versão deste teste, na avenida, devolvia **103,2 %** — o
        // desafiante, mais lento, escapava da batida que o normal levava. O que
        // se media ali era colisão com sinal trocado.
        use crate::dificuldade::Dificuldade;
        let pista = crate::pista::pista_de_teste();
        let mut normal = Carro::novo(Ponto::ZERO, 0.0);
        normal.posicionar(&pista, 300.0, 0.0);
        let mut desafiante = normal.clone();
        desafiante.limitador = Dificuldade::Desafiante.fator_jogador();

        let dt = 1.0 / 75.0;
        for _ in 0..(14.0 / dt) as u32 {
            normal.passo(&Entrada::acelerando(), &pista, dt);
            desafiante.passo(&Entrada::acelerando(), &pista, dt);
        }
        let razao = desafiante.velocidade / normal.velocidade;
        assert!(
            (razao - 0.95).abs() < 0.02,
            "o desafiante andou {:.1}% do normal (esperado ~95%): {:.2} contra {:.2} m/s",
            razao * 100.0,
            desafiante.velocidade,
            normal.velocidade
        );
    }
}
