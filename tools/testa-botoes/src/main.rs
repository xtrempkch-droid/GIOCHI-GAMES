//! Mostra na tela do aparelho qual botão está a ser premido — pela GIOCHI-ENGINE 3D.
//!
//! ## O que mudou em relação à versão do `/dev/fb0`
//!
//! A primeira versão desenhava direto no framebuffer e só existia no aparelho.
//! Esta abre a **mesma janela dos jogos** (SDL2, KMSDRM no aparelho e X11 no
//! PC), compõe o quadro por GLES com a `giochi-engine-3d` e por isso pode ser
//! vista, capturada e iterada no PC antes de ir para o aparelho.
//!
//! O que se manteve, porque era o que a ferramenta tinha de bom:
//!
//! * lê **evdev direto**, para mostrar o código do kernel (`BTN_EAST = 305`) e o
//!   nome do contrato (`/etc/giochi/buttons.map`) lado a lado;
//! * o último botão premido fica **grande e persiste** depois de largar;
//! * a sequência guiada pede os botões um de cada vez e regista cada resposta;
//! * tudo o que interessa vai para `pressoes.log`, com `flush` por linha.
//!
//! ## O log, e o que ele diz no fim
//!
//! O fecho tem uma linha `--- apertados:` com **todos** os botões que chegaram,
//! o código de cada um e quantas vezes foram premidos, mais o veredicto de cada
//! passo da sequência. É escrito logo que a sequência termina e outra vez (só a
//! linha de saída, se já estava escrito) quando o app fecha — inclusive quando
//! quem o fecha é o `SIGTERM` do launcher.

mod bmp;
mod desenho;
mod entrada;
mod fonte;
mod mapa;
mod motor;
mod registro;
mod sequencia;
mod sinais;
mod tela;
mod video;

use std::collections::BTreeMap;
use std::time::Instant;

use desenho::Estado;
use entrada::Entrada;
use giochi_engine::platform::sdl::{quit_signal, Platform, QuitSignal};
use giochi_engine::platform::window::{Window, WindowConfig};
use giochi_engine_3d::context::{self, GlState, GlesVersion};
use giochi_engine_3d::math3d::Color3D;
use giochi_engine_3d::RenderContext3D;
use sequencia::{Apertos, Sequencia};
use tela::{Tela, FUNDO};

const VERSAO: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Default)]
struct Opcoes {
    /// `--livre`: não pede botões, só mostra o que se prime.
    livre: bool,
    /// `--tamanho LARGURAxALTURA`: janela em vez de fullscreen.
    tamanho: Option<(u32, u32)>,
    /// `--quadro ARQUIVO`: grava um BMP do último quadro e sai.
    quadro: Option<String>,
    /// `--quadros N`: quantos quadros antes de sair.
    quadros: Option<u64>,
    /// `--medir`: custo por reconstrução de quadro.
    medir: bool,
    /// `--completo`: pede os 17 botões do contrato, e não só os dez do dia a dia.
    completo: bool,
    /// `--fisico`: lê os nós do hardware mesmo existindo o contrato.
    fisico: bool,
    ajuda: bool,
    versao: bool,
}

fn parse_tamanho(texto: &str) -> Result<(u32, u32), String> {
    let (l, a) = texto
        .split_once(['x', 'X'])
        .ok_or_else(|| format!("--tamanho espera LARGURAxALTURA, veio {texto:?}"))?;
    let l = l.trim().parse::<u32>().map_err(|_| "largura inválida")?;
    let a = a.trim().parse::<u32>().map_err(|_| "altura inválida")?;
    if l == 0 || a == 0 {
        return Err("--tamanho exige dimensões maiores que zero".to_string());
    }
    Ok((l, a))
}

fn opcoes(argumentos: Vec<String>) -> Result<Opcoes, String> {
    let mut o = Opcoes::default();
    let mut i = 0;
    while i < argumentos.len() {
        match argumentos[i].as_str() {
            "--livre" => {
                o.livre = true;
                i += 1;
            }
            "--tamanho" => {
                o.tamanho =
                    Some(parse_tamanho(argumentos.get(i + 1).ok_or("--tamanho sem valor")?)?);
                i += 2;
            }
            "--quadro" => {
                o.quadro = Some(argumentos.get(i + 1).ok_or("--quadro sem caminho")?.clone());
                i += 2;
            }
            "--quadros" => {
                o.quadros = Some(
                    argumentos
                        .get(i + 1)
                        .ok_or("--quadros sem valor")?
                        .parse()
                        .map_err(|_| "--quadros espera um número")?,
                );
                i += 2;
            }
            "--medir" => {
                o.medir = true;
                i += 1;
            }
            "--completo" => {
                o.completo = true;
                i += 1;
            }
            "--fisico" | "--físico" => {
                o.fisico = true;
                i += 1;
            }
            "--ajuda" | "-h" | "--help" => {
                o.ajuda = true;
                i += 1;
            }
            "--versao" | "-V" => {
                o.versao = true;
                i += 1;
            }
            outro => return Err(format!("argumento desconhecido: {outro}")),
        }
    }
    Ok(o)
}

fn ajuda() {
    println!(
        "giochi-testa-botoes {VERSAO} — mostra qual botão está a ser premido\n\
         \n\
         USO: giochi-testa-botoes [OPÇÕES]\n\
         \n\
         Sem opções, abre em fullscreen no painel e pede os botões do contrato,\n\
         um de cada vez. A tela mostra o último botão premido em letra grande e\n\
         o log fica em pressoes.log, ao lado do binário.\n\
         \n\
         OPÇÕES:\n\
         \x20 --livre             não pede botões; só mostra o que se prime\n\
         \x20 --tamanho LxA       abre uma janela desse tamanho (dev e captura)\n\
         \x20 --quadro ARQ.bmp    grava o último quadro e sai\n\
         \x20 --quadros N         sai depois de N quadros (padrão: sem limite)\n\
         \x20 --medir             imprime o custo de reconstruir a tela\n\
         \x20 --completo          pede os 17 botões do contrato (inclui L/R/L2/R2/home/cliques)\n\
         \x20 --fisico            lê o hardware em vez do contrato (diagnóstico)\n\
         \x20 --versao / --ajuda\n\
         \n\
         AMBIENTE:\n\
         \x20 GIOCHI_BUTTONS_MAP    mapa de botões (padrão /etc/giochi/buttons.map)\n\
         \x20 TESTA_BOTOES_LOG      ficheiro de log (padrão pressoes.log)\n\
         \x20 TESTA_BOTOES_INPUT    nós evdev de teste, separados por ':'\n\
         \x20 TESTA_BOTOES_TAMANHO  mesmo que --tamanho\n\
         \x20 GIOCHI_ROTATE         força a rotação (0, 90, 180, 270)"
    );
}

/// Painel em uso, antes de abrir a janela.
fn painel_do_sistema(plataforma: &Platform) -> (u32, u32) {
    if let Ok(texto) = std::env::var("TESTA_BOTOES_TAMANHO") {
        if let Ok(tamanho) = parse_tamanho(&texto) {
            return tamanho;
        }
    }
    if let Ok(modo) = plataforma.video_subsystem().desktop_display_mode(0) {
        if modo.w > 0 && modo.h > 0 {
            return (modo.w as u32, modo.h as u32);
        }
    }
    (640, 480)
}

fn main() {
    if let Err(erro) = executar() {
        eprintln!("testa-botoes: {erro}");
        std::process::exit(1);
    }
}

fn executar() -> Result<(), Box<dyn std::error::Error>> {
    let opcoes = opcoes(std::env::args().skip(1).collect())?;
    if opcoes.ajuda {
        ajuda();
        return Ok(());
    }
    if opcoes.versao {
        println!("giochi-testa-botoes {VERSAO} ({})", motor::Pintor::versao());
        return Ok(());
    }

    let mapa = mapa::ler(&mapa::caminho());
    let mut sequencia = if opcoes.livre {
        Sequencia::do_mapa(&BTreeMap::new())
    } else if opcoes.completo {
        Sequencia::do_mapa_completo(&mapa)
    } else {
        Sequencia::do_mapa(&mapa)
    };
    let mut registro = registro::Registro::abrir();
    if let Some(registro) = &registro {
        eprintln!("testa-botoes: log em {}", registro.caminho());
    } else {
        eprintln!("testa-botoes: nenhum caminho de log gravável; fica só o stderr");
    }

    // A plataforma detecta o KMSDRM sozinha quando `SDL_VIDEODRIVER` não está
    // definido, e cai para o driver do desktop quando não há DRM livre.
    let plataforma = Platform::new()?;
    sinais::instalar();

    let forcado = opcoes.tamanho.or_else(|| {
        std::env::var("TESTA_BOTOES_TAMANHO").ok().and_then(|t| parse_tamanho(&t).ok())
    });
    let (painel_largura, painel_altura) = forcado.unwrap_or_else(|| painel_do_sistema(&plataforma));
    let fullscreen = forcado.is_none();

    let pedido = GlesVersion::from_env();
    context::configure_attributes(&plataforma, pedido)?;
    let janela = Window::new_opengl(
        &plataforma,
        WindowConfig::new(painel_largura, painel_altura).fullscreen(fullscreen),
        &format!("GIOCHI TESTA BOTOES {VERSAO}"),
    )?;
    let mut render = RenderContext3D::new(context::create(&janela)?);

    // Fundo opaco: `blend` desligado porque os retângulos do texto são sólidos,
    // e `depth_test`/`cull_face` desligados porque isto é uma tela 2D — o plano
    // todo está em z=0, e ligar profundidade só criaria z-fighting entre o
    // fundo e as letras.
    render.set_state(GlState {
        depth_test: false,
        cull_face: false,
        front_face: context::FrontFace::CounterClockwise,
        blend: false,
        clear_color: Color3D::rgb(
            FUNDO[0] as f32 / 255.0,
            FUNDO[1] as f32 / 255.0,
            FUNDO[2] as f32 / 255.0,
        ),
    });

    let (fisica_largura, fisica_altura) = janela.drawable_size();
    let (mut rotacao, fonte_rotacao) = video::resolver(fisica_largura, fisica_altura);
    if fonte_rotacao == "formato do painel" {
        // Sem pista do sistema, o que vale é o painel que o SDL abriu de facto.
        rotacao = video::deduzir(fisica_largura, fisica_altura);
    }
    let (largura, altura) = video::projetar(rotacao, (fisica_largura, fisica_altura));
    let driver = plataforma.video_driver_name().to_string();

    eprintln!(
        "testa-botoes: motor {} | GLES {} em {} | driver {driver} | painel {fisica_largura}x{fisica_altura} | desenho {largura}x{altura} | rotação {rotacao} ({fonte_rotacao})",
        motor::Pintor::versao(),
        render.gles_version().major(),
        render.adapter(),
    );

    if let Some(registro) = &mut registro {
        registro.linha(&registro::linha_cabecalho(
            &registro::agora(),
            VERSAO,
            &motor::Pintor::versao(),
            &driver,
            (fisica_largura, fisica_altura),
            (largura, altura),
            &rotacao.to_string(),
            sequencia.passos.len(),
        ));
    }

    let mut pintor = motor::Pintor::novo(&mut render)?;
    let mut entrada = Entrada::abrir_com(opcoes.fisico);
    if opcoes.fisico {
        eprintln!(
            "testa-botoes: --fisico: lendo o hardware, e não o contrato (escolha explícita; uma fonte só)"
        );
    }
    if entrada.vazia() {
        eprintln!("testa-botoes: nenhum /dev/input/event* pôde ser aberto");
    }
    if !entrada.lendo_contrato() && !entrada.vazia() {
        eprintln!(
            "testa-botoes: `{}` ainda não existe — lendo os nós físicos e à espera",
            entrada::NOME_CONTRATO
        );
    }
    for nome in entrada.nomes() {
        eprintln!("testa-botoes: a ler {nome}");
    }
    // O contrato pode existir e não entregar eventos (imagem sem o
    // `SYN_REPORT`): registar quantos botões o nó declara separa "ninguém
    // premiu" de "o nó está mudo".
    let capacidades = entrada.capacidades();
    for (nome, c) in &capacidades {
        let texto = c.map(|c| c.resumo()).unwrap_or_else(|| "sysfs sem capacidades legíveis".to_string());
        eprintln!("testa-botoes: {nome}: {texto}");
    }
    if let Some(registro) = &mut registro {
        registro.linha(&format!(
            "--- {} fontes=[{}]{}",
            registro::agora(),
            entrada.nomes().join(", "),
            if entrada.lendo_contrato() { "" } else { " (sem contrato ainda)" }
        ));
        let pares: Vec<(String, Option<(usize, usize)>)> = capacidades
            .iter()
            .map(|(nome, c)| (nome.clone(), c.map(|c| (c.botoes, c.eixos))))
            .collect();
        if opcoes.fisico {
            registro.linha(&format!(
                "--- {} fonte=fisica (--fisico: contrato ignorado de proposito)",
                registro::agora()
            ));
        }
        registro.linha(&registro::linha_contrato(&registro::agora(), &pares));
    }

    let mut apertos = Apertos::default();
    let mut pressionados: BTreeMap<u16, String> = BTreeMap::new();
    let mut ultimo = String::new();
    let mut marca_anterior = u64::MAX;
    let mut tela = Tela::nova(largura, altura, rotacao);
    let iniciado = Instant::now();
    let mut fim_escrito = false;
    let mut quadros = 0u64;
    let limite_quadros = opcoes.quadros.or(if opcoes.quadro.is_some() { Some(3) } else { None });
    let mut custo_total = 0f64;
    let mut reconstrucoes = 0u64;
    let motivo;

    loop {
        if sinais::interrompido() {
            motivo = "interrompido";
            break;
        }

        let mut fechar = false;
        for evento in plataforma.poll_events() {
            if quit_signal(&evento) != QuitSignal::None {
                fechar = true;
            }
        }
        if fechar {
            motivo = "saida";
            break;
        }

        if entrada.procurar_contrato() {
            pressionados.clear();
            eprintln!(
                "testa-botoes: `{}` apareceu — passando a ler o contrato",
                entrada::NOME_CONTRATO
            );
            for nome in entrada.nomes() {
                eprintln!("testa-botoes: a ler {nome}");
            }
            if let Some(registro) = &mut registro {
                registro.linha(&format!(
                    "--- {} fonte={} (contrato apareceu; antes lia os nós físicos)",
                    registro::agora(),
                    entrada::NOME_CONTRATO
                ));
            }
        }

        for evento in entrada.ler() {
            if evento.valor == 0 {
                pressionados.remove(&evento.codigo);
                continue;
            }
            if evento.valor != 1 && evento.valor != 2 {
                continue;
            }
            let rotulo = mapa::rotulo(&mapa, evento.codigo);
            if evento.e_pressao() {
                sequencia.pressoes += 1;
                apertos.contar(evento.codigo, &rotulo);
                let pedia = if sequencia.passos.is_empty() {
                    "livre".to_string()
                } else {
                    sequencia
                        .pedido_atual()
                        .map(str::to_string)
                        .unwrap_or_else(|| "fim".to_string())
                };
                let veredicto = sequencia.conferir(&rotulo, evento.codigo);
                let linha = registro::linha_pressao(
                    &registro::agora(),
                    &pedia,
                    &rotulo,
                    evento.codigo,
                    &evento.no,
                    veredicto.as_deref(),
                );
                eprintln!("testa-botoes: {linha}");
                if let Some(registro) = &mut registro {
                    registro.linha(&linha);
                }
                ultimo = rotulo.clone();

                // O fecho é escrito **no momento em que a sequência termina**,
                // não à espera do utilizador sair: no aparelho o próximo passo
                // pode ser o launcher matar o app, e um log que só fecha no
                // `Drop` é um log que às vezes não fecha.
                if sequencia.concluida() && !fim_escrito {
                    let linhas = registro::linhas_fecho(
                        &registro::agora(),
                        "fim (sequencia completa)",
                        &sequencia.resumo(),
                        iniciado.elapsed().as_secs_f64(),
                        &apertos,
                        &sequencia.veredicto(),
                    );
                    for linha in &linhas {
                        eprintln!("testa-botoes: {linha}");
                    }
                    if let Some(registro) = &mut registro {
                        registro.linhas(&linhas);
                    }
                    fim_escrito = true;
                }
            }
            pressionados.insert(evento.codigo, rotulo);
        }

        // ---- desenho ---------------------------------------------------
        let fontes: Vec<String> = entrada.nomes().iter().map(|n| n.to_string()).collect();
        let estado = Estado {
            pressionados: &pressionados,
            ultimo: &ultimo,
            mapa: &mapa,
            sequencia: &sequencia,
            apertos: &apertos,
            fontes: &fontes,
            driver: &driver,
            rotacao: &rotacao.to_string(),
            livre: opcoes.livre,
            versao: VERSAO,
        };
        let marca = desenho::marca(&estado, (largura, altura));
        let reconstruiu = marca != marca_anterior;
        let inicio_quadro = Instant::now();
        let mut custo_layout = 0f64;
        if reconstruiu {
            desenho::montar(&mut tela, &estado);
            custo_layout = inicio_quadro.elapsed().as_secs_f64() * 1000.0;
            marca_anterior = marca;
        }

        render.begin_frame(&janela);
        pintor.desenhar(&mut render, &tela, marca)?;
        // O custo pára **antes** do `end_frame`: ele faz o swap, que espera pelo
        // vblank (16,7 ms a 60 Hz). Incluí-lo transformava 3 ms de trabalho em
        // "20 ms de reconstrução", que é o número errado para decidir o que
        // optimizar.
        let custo_quadro = inicio_quadro.elapsed().as_secs_f64() * 1000.0;

        if opcoes.quadro.is_some() && limite_quadros.is_some_and(|limite| quadros + 1 >= limite) {
            let caminho = opcoes.quadro.as_deref().unwrap_or_default();
            let (w, h) = render.drawable_size();
            let pixels = render.read_pixels(w, h)?;
            bmp::escrever(caminho, w, h, &pixels)?;
            eprintln!("testa-botoes: quadro {w}x{h} em {caminho}");
        }
        render.end_frame(&janela);

        let erro_gl = render.take_gl_error();
        if erro_gl != 0 {
            return Err(format!("erro GL 0x{erro_gl:04x} no quadro {quadros}").into());
        }

        quadros += 1;
        if reconstruiu {
            reconstrucoes += 1;
            let custo = custo_quadro;
            custo_total += custo;
            if opcoes.medir {
                eprintln!(
                    "testa-botoes: reconstrução {reconstrucoes}: {custo:.2} ms (layout {custo_layout:.2} + GPU {:.2}), {} desenho(s), {} vértice(s)",
                    custo - custo_layout,
                    pintor.desenhos(),
                    pintor.vertices()
                );
            }
        }

        if limite_quadros.is_some_and(|limite| quadros >= limite) {
            motivo = "fim dos quadros";
            break;
        }

        // 16 ms: o olho não distingue mais que isto, e o sono é o único custo
        // quando a tela está parada (a malha só é reconstruída quando muda).
        plataforma.delay_ms(16);
    }

    // ---- fecho do log ---------------------------------------------------
    //
    // A lista de botões apertados é impressa **sempre** na consola e escrita no
    // log, tenha a sequência terminado ou não: é a resposta que se leva do
    // aparelho, e não pode depender de o utilizador ter completado os dez passos.
    let decorrido = iniciado.elapsed().as_secs_f64();
    let lista = format!("--- apertados: {}", apertos.lista());
    let aviso = registro::aviso_sem_sincronismo(apertos.total(), entrada.sincronismos());
    let veredicto = format!("--- {}", sequencia.veredicto());
    if !fim_escrito {
        let linhas = registro::linhas_fecho(
            &registro::agora(),
            motivo,
            &sequencia.resumo(),
            decorrido,
            &apertos,
            &sequencia.veredicto(),
        );
        for linha in &linhas {
            eprintln!("testa-botoes: {linha}");
        }
        if let Some(registro) = &mut registro {
            registro.linhas(&linhas);
        }
    } else {
        // A sequência já fechou o bloco; o log só ganha a hora da saída.
        let linha = format!("=== {} saida ({motivo})", registro::agora());
        eprintln!("testa-botoes: {linha}");
        if let Some(registro) = &mut registro {
            registro.linha(&linha);
        }
    }
    if let Some(aviso) = &aviso {
        eprintln!("testa-botoes: {aviso}");
        if let Some(registro) = &mut registro {
            registro.linha(aviso);
        }
    }
    println!("{lista}");
    println!("{veredicto}");

    let media = if reconstrucoes > 0 { custo_total / reconstrucoes as f64 } else { 0.0 };
    eprintln!(
        "testa-botoes: {quadros} quadro(s), {reconstrucoes} reconstrução(ões), média {media:.2} ms por reconstrução"
    );

    pintor.liberar(&mut render);
    render.release_all();
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn sem_argumentos_nao_pede_botoes_nem_janela_forcada() {
        let o = opcoes(Vec::new()).expect("opções");
        assert!(!o.livre);
        assert_eq!(o.tamanho, None);
        assert_eq!(o.quadro, None);
        assert_eq!(o.quadros, None);
    }

    #[test]
    fn todas_as_opcoes_sao_entendidas() {
        let o = opcoes(
            [
                "--livre",
                "--tamanho",
                "800x480",
                "--quadro",
                "/tmp/a.bmp",
                "--quadros",
                "10",
                "--medir",
            ]
            .map(String::from)
            .to_vec(),
        )
        .expect("opções");
        assert!(o.livre);
        assert_eq!(o.tamanho, Some((800, 480)));
        assert_eq!(o.quadro.as_deref(), Some("/tmp/a.bmp"));
        assert_eq!(o.quadros, Some(10));
        assert!(o.medir);
    }

    #[test]
    fn tamanho_invalido_da_erro_com_a_opcao() {
        assert!(opcoes(["--tamanho", "640"].map(String::from).to_vec()).is_err());
        assert!(opcoes(["--tamanho", "0x480"].map(String::from).to_vec()).is_err());
        assert!(opcoes(["--quadros", "muitos"].map(String::from).to_vec()).is_err());
        assert!(opcoes(["--inexistente"].map(String::from).to_vec()).is_err());
    }

    #[test]
    fn tamanho_negativo_nao_e_numero() {
        assert!(parse_tamanho("-1x480").is_err());
    }
}
