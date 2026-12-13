//! Leitura dos nós `evdev` (`/dev/input/event*`).
//!
//! A ferramenta lê evdev **direto** e não pelo SDL de propósito: o SDL entrega
//! um índice de botão da convenção dele, e o que se está a diagnosticar é
//! justamente a diferença entre o código que o kernel emite (`BTN_EAST = 305`) e
//! o nome que o contrato lhe dá (`a`). Um `joystick button 1` no meio do
//! caminho apagava a informação que interessa.
//!
//! ## O contrato do sistema (`Giochi Gamepad`)
//!
//! O GIOCHI-SYSTEM publica **um** controle virtual com 17 botões e 4 eixos, e o
//! daemon traduz o hardware de cada placa para esse layout
//! (`docs/entrada-para-equipes.md`). Este módulo segue as três regras do guia:
//! abre **pelo nome**, usa **uma fonte só** e **ignora o código que não
//! conhece** — volume, power e ruído ficam de fora, porque `KEY_VOLUMEUP` não é
//! botão de gamepad.

use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Struct do kernel: `timeval` (16) + tipo (2) + código (2) + valor (4).
pub const EVENTO_TAMANHO: usize = 24;
/// Abre o nó sem bloquear na leitura (`O_NONBLOCK`).
const O_NONBLOCK: i32 = 0o4000;
const EV_KEY: u16 = 0x01;
const EV_SYN: u16 = 0x00;
const SYN_REPORT: u16 = 0x00;
/// `BTN_MISC`..=`BTN_DPAD_RIGHT` cobre tudo o que um controle declara.
const BTN_INICIO: u16 = 0x120;
const BTN_FIM: u16 = 0x2ff;

/// Nome do controle virtual do contrato. Lido **primeiro** quando existe.
pub const NOME_CONTRATO: &str = "Giochi Gamepad";

/// Uma pressão (ou solta) que interessa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evento {
    pub codigo: u16,
    /// `1` = pressão, `2` = repetição, `0` = solta.
    pub valor: i32,
    /// Nó de onde veio — distingue o contrato do driver no log.
    pub no: String,
}

impl Evento {
    /// Só a borda conta: manter o dedo gera repetições (valor 2) que fariam a
    /// sequência avançar sozinha.
    pub fn e_pressao(&self) -> bool {
        self.valor == 1
    }
}

/// Um nó aberto.
pub struct Fonte {
    arquivo: File,
    pub nome: String,
    /// Caminho do nó, para reler o `sysfs` depois de abrir.
    caminho: PathBuf,
}

impl Fonte {
    /// Abre um nó sem bloquear. O nome é o que o `sysfs` declara, ou o ficheiro.
    pub fn abrir(caminho: &Path) -> Option<Self> {
        let arquivo = OpenOptions::new()
            .read(true)
            .custom_flags(O_NONBLOCK)
            .open(caminho)
            .ok()?;
        let nome = nome_do_dispositivo(caminho).unwrap_or_else(|| {
            caminho.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
        });
        Some(Self { arquivo, nome, caminho: caminho.to_path_buf() })
    }
}

/// Nome do nó em `/sys/class/input/<event>/device/name`.
pub fn nome_do_dispositivo(caminho: &Path) -> Option<String> {
    let arquivo = caminho.file_name()?.to_str()?;
    let sys = format!("/sys/class/input/{arquivo}/device/name");
    let bruto = std::fs::read_to_string(sys).ok()?;
    Some(bruto.trim_end_matches('\n').to_string())
}

/// `true` quando o registo é um `EV_SYN/SYN_REPORT`.
///
/// Separado de [`decodificar`] porque este interessa mesmo quando **não** é
/// tecla: é o fim de pacote que diz se o nó publica eventos como o evdev manda.
pub fn e_sincronismo(pedaco: &[u8]) -> bool {
    if pedaco.len() < EVENTO_TAMANHO {
        return false;
    }
    let tipo = u16::from_le_bytes([pedaco[16], pedaco[17]]);
    let codigo = u16::from_le_bytes([pedaco[18], pedaco[19]]);
    tipo == EV_SYN && codigo == SYN_REPORT
}

/// Traduz um pedaço de 24 bytes num evento, se for uma tecla de controle.
pub fn decodificar(pedaco: &[u8], no: &str) -> Option<Evento> {
    if pedaco.len() < EVENTO_TAMANHO {
        return None;
    }
    let tipo = u16::from_le_bytes([pedaco[16], pedaco[17]]);
    if tipo != EV_KEY {
        return None;
    }
    let codigo = u16::from_le_bytes([pedaco[18], pedaco[19]]);
    if !(BTN_INICIO..=BTN_FIM).contains(&codigo) {
        return None;
    }
    let valor = i32::from_le_bytes([pedaco[20], pedaco[21], pedaco[22], pedaco[23]]);
    Some(Evento { codigo, valor, no: no.to_string() })
}

/// Abre o nó do contrato, ou todos os que declaram botões.
///
/// Existindo `Giochi Gamepad`, ele é a fonte **única** — o mesmo critério dos
/// jogos, para a ferramenta medir o que o jogo vê, e não outra coisa.
///
/// Devolve também se a fonte é o contrato: quem fica a ler os nós físicos tem
/// de voltar a procurar, porque o `giochi-gamepad` pode criar o nó dele depois
/// de o app já ter aberto os dispositivos.
pub fn abrir_dispositivos() -> (Vec<Fonte>, bool) {
    let Ok(dir) = std::fs::read_dir("/dev/input") else {
        return (Vec::new(), false);
    };
    let mut candidatos: Vec<PathBuf> = dir
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("event"))
        })
        .collect();
    candidatos.sort();

    let contrato: Vec<&PathBuf> = candidatos
        .iter()
        .filter(|p| nome_do_dispositivo(p).as_deref() == Some(NOME_CONTRATO))
        .collect();
    let achou_contrato = !contrato.is_empty();
    let escolhidos: Vec<&PathBuf> = if achou_contrato {
        vec![contrato[0]]
    } else {
        candidatos.iter().collect()
    };

    let abertos = escolhidos.into_iter().filter_map(|caminho| Fonte::abrir(caminho)).collect();
    (abertos, achou_contrato)
}

/// Abre **todos** os nós exceto o contrato.
///
/// Existe para o caso que o guia do sistema descreve como pendente: imagem com
/// o nó `Giochi Gamepad` e sem entrega de eventos (anterior ao fix do
/// `SYN_REPORT`). Nessa imagem o contrato é inútil e o que resta é o físico.
///
/// É **opt-in** (`--fisico`) de propósito: somar fontes foi o defeito do
/// `neon-drift` (acender acelerar e frear), e um fallback automático esconderia
/// o defeito do sistema em vez de o mostrar. Aqui o operador escolhe, e a
/// escolha vai para o log.
pub fn abrir_fisico() -> Vec<Fonte> {
    let Ok(dir) = std::fs::read_dir("/dev/input") else {
        return Vec::new();
    };
    let mut caminhos: Vec<PathBuf> = dir
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("event"))
        })
        .collect();
    caminhos.sort();
    caminhos
        .into_iter()
        .filter(|p| nome_do_dispositivo(p).as_deref() != Some(NOME_CONTRATO))
        .filter_map(|p| Fonte::abrir(&p))
        .collect()
}

/// Fontes fixas, para testar no PC sem `/dev/input` (ver `TESTA_BOTOES_INPUT`).
fn fontes_do_ambiente() -> Option<Vec<Fonte>> {
    let lista = std::env::var("TESTA_BOTOES_INPUT").ok()?;
    let fontes: Vec<Fonte> = lista
        .split(':')
        .filter(|caminho| !caminho.trim().is_empty())
        .filter_map(|caminho| Fonte::abrir(Path::new(caminho.trim())))
        .collect();
    Some(fontes)
}

/// Quantos bits estão acesos num bitmap de capacidades do `sysfs`.
///
/// O kernel imprime o bitmap em palavras de 64 bits, da mais significativa para
/// a menos, cada uma em hex sem zeros à esquerda:
///
/// ```text
/// f00000000 0 0 0 7fdb000000000000 0 0 0 0   -> 17 bits
/// ```
///
/// A ordem não importa para **contar**, e é só isso que a ferramenta precisa:
/// um bitmap com 17 bits é o contrato completo (13 face/ombro + 4 direcional).
pub fn contar_bits(bitmap: &str) -> usize {
    bitmap
        .split_whitespace()
        .filter_map(|palavra| u64::from_str_radix(palavra, 16).ok())
        .map(|palavra| palavra.count_ones() as usize)
        .sum()
}

/// O que o nó declara, lido do `sysfs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capacidades {
    pub botoes: usize,
    pub eixos: usize,
}

impl Capacidades {
    /// Lê `capabilities/key` e `capabilities/abs` do nó em `/sys/class/input`.
    pub fn do_no(nome_do_arquivo: &str) -> Option<Self> {
        let base = format!("/sys/class/input/{nome_do_arquivo}/device/capabilities");
        let chaves = std::fs::read_to_string(format!("{base}/key")).ok()?;
        let eixos = std::fs::read_to_string(format!("{base}/abs")).unwrap_or_default();
        Some(Self { botoes: contar_bits(&chaves), eixos: contar_bits(&eixos) })
    }

    /// Veredicto de uma linha, para o log.
    ///
    /// A distinção é a mesma do `giochi-selftest`: **nó presente** não prova
    /// entrega de eventos. Um `Giochi Gamepad` com 17 botões e 0 apertos é o
    /// sintoma de imagem sem o `SYN_REPORT`, e não de um botão avariado — por
    /// isso o número vai para o log junto do nome do nó.
    pub fn resumo(self) -> String {
        if self.botoes == 0 && self.eixos == 0 {
            "no sem capacidade declarada".to_string()
        } else {
            format!("{} botao(oes) e {} eixo(s)", self.botoes, self.eixos)
        }
    }
}

/// Conjunto de nós em leitura, com a procura periódica do contrato.
pub struct Entrada {
    fontes: Vec<Fonte>,
    /// Caminhos vindos do ambiente: não há contrato a procurar.
    fixa: bool,
    lendo_contrato: bool,
    proxima_procura: Instant,
    /// Quantos `EV_SYN/SYN_REPORT` chegaram desde o arranque.
    ///
    /// É o sinal que separa "o nó entrega pacotes" de "o nó entrega teclas
    /// soltas". A imagem do R35S de 17/11/2026 tem o daemon sem o
    /// reencaminhamento do `SYN_REPORT`: as teclas chegam, os pacotes não, e o
    /// kernel acaba por perder eventos — medido em 18/11/2026: 12 de 20 chaves
    /// e 1 de 20 sincronismos. Contar o `SYN` é o que transforma o sintoma em
    /// diagnóstico.
    sincronismos: u64,
}

impl Entrada {
    /// Abre as fontes do sistema (ou as de `TESTA_BOTOES_INPUT`).
    ///
    /// `forcar_fisico` é o `--fisico`: ignora o contrato e lê o hardware.
    pub fn abrir_com(forcar_fisico: bool) -> Self {
        if let Some(fontes) = fontes_do_ambiente() {
            return Self {
                fontes,
                fixa: true,
                lendo_contrato: false,
                proxima_procura: Instant::now() + Duration::from_secs(3600),
                sincronismos: 0,
            };
        }
        if forcar_fisico {
            return Self {
                fontes: abrir_fisico(),
                fixa: true,
                lendo_contrato: false,
                proxima_procura: Instant::now() + Duration::from_secs(3600),
                sincronismos: 0,
            };
        }
        let (fontes, lendo_contrato) = abrir_dispositivos();
        Self {
            fontes,
            fixa: false,
            lendo_contrato,
            proxima_procura: Instant::now() + Duration::from_secs(2),
            sincronismos: 0,
        }
    }

    /// Conjunto explícito de nós, para os testes.
    #[cfg(test)]
    pub fn de_fontes(fontes: Vec<Fonte>) -> Self {
        Self {
            fontes,
            fixa: true,
            lendo_contrato: false,
            proxima_procura: Instant::now() + Duration::from_secs(3600),
            sincronismos: 0,
        }
    }

    pub fn nomes(&self) -> Vec<&str> {
        self.fontes.iter().map(|f| f.nome.as_str()).collect()
    }

    /// Capacidades de cada nó, na ordem de [`Entrada::nomes`].
    pub fn capacidades(&self) -> Vec<(String, Option<Capacidades>)> {
        self.fontes
            .iter()
            .map(|fonte| {
                let arquivo = fonte
                    .caminho
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                (fonte.nome.clone(), Capacidades::do_no(&arquivo))
            })
            .collect()
    }

    pub fn vazia(&self) -> bool {
        self.fontes.is_empty()
    }

    pub fn lendo_contrato(&self) -> bool {
        self.lendo_contrato
    }

    /// Lê tudo o que houver, sem bloquear.
    pub fn ler(&mut self) -> Vec<Evento> {
        let mut eventos = Vec::new();
        for fonte in &mut self.fontes {
            let mut buffer = [0u8; EVENTO_TAMANHO * 32];
            let lidos = match fonte.arquivo.read(&mut buffer) {
                Ok(n) => n,
                // `EAGAIN` é o caso normal: nada aconteceu neste nó.
                Err(_) => continue,
            };
            for pedaco in buffer[..lidos].chunks_exact(EVENTO_TAMANHO) {
                if e_sincronismo(pedaco) {
                    self.sincronismos += 1;
                }
                if let Some(evento) = decodificar(pedaco, &fonte.nome) {
                    eventos.push(evento);
                }
            }
        }
        eventos
    }

    /// Quantos `SYN_REPORT` chegaram desde o arranque.
    pub fn sincronismos(&self) -> u64 {
        self.sincronismos
    }

    /// Volta a procurar o contrato a cada 2 s, enquanto ele não existir.
    ///
    /// Devolve `true` quando a fonte mudou — o chamador regista a troca, porque
    /// um `no=gpio-keys-control` numa linha antiga e `no=Giochi Gamepad` numa
    /// nova são a diferença entre "o driver emite" e "o jogo recebe".
    pub fn procurar_contrato(&mut self) -> bool {
        if self.fixa || self.lendo_contrato || Instant::now() < self.proxima_procura {
            return false;
        }
        self.proxima_procura = Instant::now() + Duration::from_secs(2);
        let (fontes, achou) = abrir_dispositivos();
        if achou && !fontes.is_empty() {
            self.fontes = fontes;
            self.lendo_contrato = true;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::io::Write;

    fn evento(codigo: u16, valor: i32) -> [u8; EVENTO_TAMANHO] {
        let mut bytes = [0u8; EVENTO_TAMANHO];
        bytes[16..18].copy_from_slice(&EV_KEY.to_le_bytes());
        bytes[18..20].copy_from_slice(&codigo.to_le_bytes());
        bytes[20..24].copy_from_slice(&valor.to_le_bytes());
        bytes
    }

    #[test]
    fn decodifica_uma_pressao_de_botao() {
        let evento = decodificar(&evento(305, 1), "Giochi Gamepad").expect("evento");
        assert_eq!(evento.codigo, 305);
        assert_eq!(evento.valor, 1);
        assert!(evento.e_pressao());
        assert_eq!(evento.no, "Giochi Gamepad");
    }

    #[test]
    fn repeticao_nao_e_pressao() {
        assert!(!decodificar(&evento(305, 2), "x").unwrap().e_pressao());
    }

    #[test]
    fn codigo_fora_da_faixa_de_botoes_e_ignorado() {
        // `KEY_ENTER` (28) chega pelo mesmo nó, e não é botão de controle.
        assert!(decodificar(&evento(28, 1), "x").is_none());
        // Relógio (EV_SYN = 0) também não.
        let mut sincronismo = [0u8; EVENTO_TAMANHO];
        sincronismo[18..20].copy_from_slice(&305u16.to_le_bytes());
        sincronismo[20..24].copy_from_slice(&1i32.to_le_bytes());
        assert!(decodificar(&sincronismo, "x").is_none());
    }

    #[test]
    fn a_entrada_fixa_nao_procura_contrato() {
        // `TESTA_BOTOES_INPUT` e `--fisico` fixam a fonte: procurar o contrato
        // a cada 2 s trocaria a fonte a meio da medição.
        let dir = std::env::temp_dir().join("testa-botoes-fixa");
        std::fs::create_dir_all(&dir).unwrap();
        let caminho = dir.join("evento-fixo");
        std::fs::write(&caminho, evento(305, 1)).unwrap();
        let fonte = Fonte::abrir(&caminho).expect("abrir");
        let mut entrada = Entrada::de_fontes(vec![fonte]);
        assert!(!entrada.procurar_contrato(), "fonte fixa não troca");
        assert_eq!(entrada.sincronismos(), 0, "sem SYN no ficheiro");
    }

    #[test]
    fn reconhece_o_fim_de_pacote() {
        let mut syn = [0u8; EVENTO_TAMANHO];
        // EV_SYN (0) + SYN_REPORT (0) já são zero; o valor também.
        assert!(e_sincronismo(&syn));
        syn[16] = 1; // EV_KEY
        assert!(!e_sincronismo(&syn));
        assert!(!e_sincronismo(&evento(305, 1)));
        assert!(!e_sincronismo(&[0u8; 4]));
    }

    #[test]
    fn pedaco_incompleto_nao_e_lido_como_evento() {
        assert!(decodificar(&[0u8; 10], "x").is_none());
    }

    #[test]
    fn o_bitmap_de_17_botoes_do_contrato_conta_17() {
        // Bitmap real do `Giochi Gamepad` no R35S, medido em 18/11/2026:
        // 13 face/ombro (304..318) + 4 do direcional (544..547).
        let lido = "f00000000 0 0 0 7fdb000000000000 0 0 0 0";
        assert_eq!(contar_bits(lido), 17);
        assert_eq!(contar_bits("1b"), 4, "ABS_X, ABS_Y, ABS_RX, ABS_RY");
        assert_eq!(contar_bits(""), 0);
        assert_eq!(contar_bits("0 0 0"), 0);
        // Um bitmap maior que `u64` por palavra não existe no `sysfs`, mas hex
        // inválido tem de contar zero em vez de rebentar.
        assert_eq!(contar_bits("zz"), 0);
    }

    #[test]
    fn o_resumo_diz_botoes_e_eixos() {
        let c = Capacidades { botoes: 17, eixos: 4 };
        assert_eq!(c.resumo(), "17 botao(oes) e 4 eixo(s)");
        assert_eq!(Capacidades::default().resumo(), "no sem capacidade declarada");
    }

    #[test]
    fn le_um_ficheiro_com_eventos_como_se_fosse_um_no() {
        // O caminho de teste é um ficheiro comum: no PC não há /dev/input
        // acessível, e sem isto o fluxo ler → log era só afirmado.
        let dir = std::env::temp_dir().join("testa-botoes-evento");
        std::fs::create_dir_all(&dir).unwrap();
        let caminho = dir.join("evento-teste");
        let mut arquivo = std::fs::File::create(&caminho).unwrap();
        arquivo.write_all(&evento(304, 1)).unwrap();
        arquivo.write_all(&evento(304, 0)).unwrap();
        arquivo.write_all(&evento(544, 1)).unwrap();
        drop(arquivo);

        let fonte = Fonte::abrir(&caminho).expect("abrir");
        let mut entrada = Entrada::de_fontes(vec![fonte]);
        let eventos = entrada.ler();
        assert_eq!(eventos.len(), 3);
        assert_eq!(eventos[0].codigo, 304);
        assert_eq!(eventos[1].valor, 0);
        assert_eq!(eventos[2].codigo, 544);
    }
}
