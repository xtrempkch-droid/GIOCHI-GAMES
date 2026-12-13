//! O log da sessão.
//!
//! **O ficheiro é o único canal.** Quem usa o aparelho não tem SSH aberto a
//! olhar, e quem lê não pode depender de estar ligado na hora certa. Por isso o
//! log é escrito linha a linha com `flush` imediato e o primeiro caminho
//! gravável vence: `TESTA_BOTOES_LOG`, ao lado do binário, `/tmp`.
//!
//! O fecho tem de dizer **três** coisas: até onde a sequência chegou, **quais
//! botões foram apertados** (com o código e quantas vezes) e o veredicto de cada
//! passo. Sem a lista de apertos, um log sem linhas de pressão não distingue
//! "ninguém premiu nada" de "os eventos não chegaram".

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::sequencia::Apertos;

/// Um ficheiro de log aberto em modo `append`.
pub struct Registro {
    arquivo: File,
    caminho: String,
}

impl Registro {
    /// Abre o primeiro caminho gravável.
    pub fn abrir() -> Option<Self> {
        Self::abrir_entre(candidatos())
    }

    /// Abre o primeiro caminho gravável de uma lista, para os testes.
    pub fn abrir_entre(candidatos: Vec<PathBuf>) -> Option<Self> {
        for caminho in candidatos {
            if let Ok(arquivo) = OpenOptions::new().create(true).append(true).open(&caminho) {
                return Some(Self { arquivo, caminho: caminho.display().to_string() });
            }
        }
        None
    }

    pub fn caminho(&self) -> &str {
        &self.caminho
    }

    /// Escreve uma linha e força-a para o disco.
    ///
    /// O `flush` não é zelo: um app morto com `SIGKILL` leva o buffer do `stdio`
    /// consigo, e o log que existe para sobreviver ao app não pode morrer com ele.
    pub fn linha(&mut self, texto: &str) {
        let _ = writeln!(self.arquivo, "{texto}");
        let _ = self.arquivo.flush();
    }

    /// Escreve várias linhas, cada uma com o seu `flush`.
    pub fn linhas(&mut self, linhas: &[String]) {
        for linha in linhas {
            self.linha(linha);
        }
    }
}

/// Caminho do log ao lado do app, se houver um.
///
/// O diretório do app é o **avô** do binário
/// (`…/testa-botoes/bin/giochi-testa-botoes` → `…/testa-botoes`), que é onde o
/// pacote instala. Quando o binário está solto numa pasta de primeiro nível
/// (`/tmp/giochi-testa-botoes`) esse avô seria `/`, e escrever em `/` não é
/// "ao lado do app" — é lixo na raiz do sistema de ficheiros.
fn ao_lado_do_app(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent().and_then(Path::parent)?;
    // `Path::parent` de `/user/apps/testa-botoes` é `/user/apps`; de `/` é
    // `None`. O que se rejeita é o app instalado na própria raiz.
    dir.parent()?;
    Some(dir.join("pressoes.log"))
}

/// Caminhos tentados, por ordem de preferência.
///
/// `$TESTA_BOTOES_LOG`, ao lado do app, `/tmp`.
fn candidatos() -> Vec<PathBuf> {
    let mut lista: Vec<PathBuf> = Vec::new();
    if let Ok(definido) = std::env::var("TESTA_BOTOES_LOG") {
        lista.push(PathBuf::from(definido));
    }
    if let Ok(exe) = std::env::current_exe() {
        lista.extend(ao_lado_do_app(&exe));
    }
    lista.push(PathBuf::from("/tmp/testa-botoes.log"));
    lista
}

/// Hora local do aparelho, formato `HH:MM:SS`.
///
/// Sem isto o log é uma lista de linhas sem ordem temporal: não se distingue
/// "premi os dez em oito segundos" de "premi um e desistiu".
pub fn agora() -> String {
    let Ok(relogio) = std::fs::read_to_string("/proc/uptime") else {
        return "--:--:--".to_string();
    };
    let segundos: f64 = relogio
        .split_whitespace()
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0);
    let s = segundos as u64;
    format!("{:02}:{:02}:{:02}", (s / 3600) % 24, (s / 60) % 60, s % 60)
}

/// Cabeçalho por execução: quem lê o ficheiro dias depois precisa de saber em
/// que aparelho, com que painel, com que motor e com que versão correu.
#[allow(clippy::too_many_arguments)]
pub fn linha_cabecalho(
    hora: &str,
    versao: &str,
    motor: &str,
    driver: &str,
    painel: (u32, u32),
    desenho: (u32, u32),
    rotacao: &str,
    passos: usize,
) -> String {
    format!(
        "=== {hora} arranque v{versao} motor={motor} driver={driver} painel={}x{} desenho={}x{} rotacao={rotacao} passos={passos}",
        painel.0, painel.1, desenho.0, desenho.1
    )
}

/// Linha do contrato: **nó presente** e **eventos a chegar** são coisas
/// diferentes, e o log tem de as separar.
///
/// É a distinção do `giochi-selftest` do sistema: o `Giochi Gamepad` pode
/// existir, ter os 17 botões e nenhum evento sair dele — foi o que aconteceu
/// nas imagens anteriores a 18/11/2026, em que o daemon não reencaminhava o
/// `SYN_REPORT` (`docs/entrada-para-equipes.md`). Sem esta linha, `apertados:
/// nenhum` no fim tanto pode ser "ninguém premiu" como "o nó está mudo".
pub fn linha_contrato(hora: &str, fontes: &[(String, Option<(usize, usize)>)]) -> String {
    let descricao: Vec<String> = fontes
        .iter()
        .map(|(nome, capacidades)| match capacidades {
            Some((botoes, eixos)) => format!("{nome}[{botoes} btn, {eixos} eixo(s)]"),
            None => format!("{nome}[sem sysfs]"),
        })
        .collect();
    format!("--- {hora} contrato: {}", descricao.join(" | "))
}

/// Linha de uma pressão, com tudo o que é preciso para reconstruir a sessão.
#[allow(clippy::too_many_arguments)]
pub fn linha_pressao(
    hora: &str,
    pedia: &str,
    rotulo: &str,
    codigo: u16,
    no: &str,
    veredicto: Option<&str>,
) -> String {
    let mut linha = format!("{hora} pedia={pedia} veio={rotulo} codigo={codigo} no={no}");
    if let Some(veredicto) = veredicto {
        linha.push_str(" | ");
        linha.push_str(&veredicto.replace('\n', " | "));
    }
    linha
}

/// Aviso de nó mudo, quando ele se aplica.
///
/// `Some(linha)` quando chegaram teclas e **nenhum** fim de pacote. É a
/// assinatura da imagem anterior a 18/11/2026, em que o daemon do sistema não
/// reencaminhava o `SYN_REPORT`: o kernel não fecha o pacote no cliente, o
/// buffer acaba por transbordar e eventos se perdem.
///
/// A frase diz o que fazer — regravar com um build posterior à correção — em
/// vez de deixar o operador a procurar um botão avariado que não existe.
pub fn aviso_sem_sincronismo(apertos: u64, sincronismos: u64) -> Option<String> {
    if apertos == 0 || sincronismos > 0 {
        return None;
    }
    Some(format!(
        "--- aviso: {apertos} pressao(oes) e nenhum SYN_REPORT — o no nao fecha pacote; \
         imagem anterior a 18/11/2026, precisa de rebuild (o codigo do fix esta no GIOCHI-SYSTEM)"
    ))
}

/// Bloco de fecho: o motivo, o resumo, **a lista de botões apertados** e o
/// veredicto de cada passo.
pub fn linhas_fecho(
    hora: &str,
    motivo: &str,
    resumo: &str,
    decorrido: f64,
    apertos: &Apertos,
    veredicto: &str,
) -> Vec<String> {
    vec![
        format!("=== {hora} {motivo}: {resumo} em {}", duracao(decorrido)),
        format!("--- apertados: {}", apertos.lista()),
        format!("--- {veredicto}"),
    ]
}

/// `12.3 s`, `1 min 02.0 s` — o tempo da sessão como se lê num relatório.
pub fn duracao(segundos: f64) -> String {
    if segundos < 60.0 {
        format!("{segundos:.1} s")
    } else {
        format!("{} min {:04.1} s", (segundos / 60.0) as u64, segundos % 60.0)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_cabecalho_tem_aparelho_motor_e_versao() {
        let linha = linha_cabecalho(
            "00:11:28",
            "1.0.0",
            "giochi-engine-3d 0.5.1",
            "KMSDRM",
            (720, 1280),
            (1280, 720),
            "90 ccw (270 cw)",
            10,
        );
        for trecho in ["arranque v1.0.0", "motor=giochi-engine-3d 0.5.1", "driver=KMSDRM", "painel=720x1280", "desenho=1280x720", "rotacao=90 ccw", "passos=10"] {
            assert!(linha.contains(trecho), "falta {trecho:?} em {linha}");
        }
    }

    #[test]
    fn a_linha_do_contrato_diz_quantos_botoes_o_no_declara() {
        let fontes = vec![("Giochi Gamepad".to_string(), Some((17usize, 4usize)))];
        let linha = linha_contrato("00:11:28", &fontes);
        assert!(linha.contains("Giochi Gamepad[17 btn, 4 eixo(s)]"), "{linha}");

        let sem_sysfs = vec![("nodev".to_string(), None)];
        assert!(linha_contrato("00:00:00", &sem_sysfs).contains("sem sysfs"));
    }

    #[test]
    fn a_linha_de_pressao_leval_o_pedido_e_o_veredicto() {
        let linha = linha_pressao(
            "00:11:30",
            "A",
            "X",
            307,
            "Giochi Gamepad",
            Some("A esperado=305 obtido=307 ERRO (veio X)"),
        );
        for trecho in ["pedia=A", "veio=X", "codigo=307", "no=Giochi Gamepad", "esperado=305", "ERRO"] {
            assert!(linha.contains(trecho), "falta {trecho:?} em {linha}");
        }
        assert!(!linha.contains('\n'), "uma pressão, uma linha: {linha}");
    }

    #[test]
    fn o_fecho_diz_quais_botoes_foram_apertados() {
        let mut apertos = Apertos::default();
        apertos.contar(305, "A");
        apertos.contar(305, "A");
        apertos.contar(304, "B");
        let linhas = linhas_fecho(
            "00:11:37",
            "fim",
            "10/10 ok, 0 erro(s)",
            8.4,
            &apertos,
            "veredicto: A=OK | B=OK",
        );
        assert_eq!(linhas.len(), 3);
        assert!(linhas[0].contains("00:11:37 fim: 10/10 ok, 0 erro(s) em 8.4 s"), "{}", linhas[0]);
        assert!(linhas[1].contains("apertados: B(304) x1, A(305) x2"), "{}", linhas[1]);
        assert!(linhas[2].contains("A=OK"), "{}", linhas[2]);
    }

    #[test]
    fn o_aviso_so_aparece_com_teclas_e_sem_pacote() {
        assert!(aviso_sem_sincronismo(0, 0).is_none(), "ninguém premiu");
        assert!(aviso_sem_sincronismo(5, 3).is_none(), "o nó fecha pacote");
        let aviso = aviso_sem_sincronismo(12, 0).expect("aviso");
        assert!(aviso.contains("12 pressao(oes)"), "{aviso}");
        assert!(aviso.contains("SYN_REPORT"), "{aviso}");
        assert!(aviso.contains("rebuild"), "{aviso}");
    }

    #[test]
    fn o_fecho_sem_apertos_diz_nenhum() {
        let linhas = linhas_fecho("00:00:01", "interrompido", "0/10 ok, 0 erro(s)", 1.0, &Apertos::default(), "veredicto: modo livre");
        assert!(linhas[1].contains("apertados: nenhum"), "{}", linhas[1]);
    }

    #[test]
    fn a_duracao_muda_de_unidade_onde_deve() {
        assert_eq!(duracao(8.44), "8.4 s");
        assert_eq!(duracao(62.5), "1 min 02.5 s");
    }

    #[test]
    fn binario_solto_nao_escreve_na_raiz() {
        // `/tmp/giochi-testa-botoes` tem `/` como avô do executável: escrever
        // ali seria criar `/pressoes.log`, que não é "ao lado do app".
        assert_eq!(ao_lado_do_app(Path::new("/tmp/giochi-testa-botoes")), None);
        assert_eq!(
            ao_lado_do_app(Path::new("/user/apps/testa-botoes/bin/giochi-testa-botoes")),
            Some(PathBuf::from("/user/apps/testa-botoes/pressoes.log"))
        );
        assert_eq!(
            ao_lado_do_app(Path::new("/home/charles/Giochi/GIOCHI-GAMES/tools/testa-botoes/target/debug/giochi-testa-botoes")),
            Some(PathBuf::from("/home/charles/Giochi/GIOCHI-GAMES/tools/testa-botoes/target/pressoes.log"))
        );
    }

    #[test]
    fn o_log_cresce_por_append_e_nao_torna_a_truncar() {
        // Duas sessões no mesmo ficheiro: a segunda não pode apagar a primeira.
        let dir = std::env::temp_dir().join("testa-botoes-log");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let caminho = dir.join("pressoes.log");
        std::env::set_var("TESTA_BOTOES_LOG", &caminho);

        let mut primeiro = Registro::abrir_entre(candidatos()).expect("primeiro log");
        assert_eq!(primeiro.caminho(), caminho.to_str().unwrap());
        primeiro.linha("=== sessao 1");

        let mut segundo = Registro::abrir_entre(candidatos()).expect("segundo log");
        segundo.linha("=== sessao 2");
        drop((primeiro, segundo));

        let texto = std::fs::read_to_string(&caminho).unwrap();
        assert!(texto.contains("sessao 1"), "{texto}");
        assert!(texto.contains("sessao 2"), "{texto}");
        std::env::remove_var("TESTA_BOTOES_LOG");
    }
}
