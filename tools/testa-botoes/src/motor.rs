//! Desenho pela GIOCHI-ENGINE 3D.
//!
//! ## Por que a engine, e não o `/dev/fb0`
//!
//! A primeira versão escrevia direto no framebuffer. Funcionava enquanto o
//! launcher não tomava o console, não tinha texto decente e não existia no PC.
//! Com a engine, a janela é a mesma dos jogos (SDL2 + KMSDRM no aparelho, X11
//! no PC), o quadro é composto por GLES e o teste no PC vê exatamente o que o
//! aparelho vê.
//!
//! ## Por que retângulos e não texturas
//!
//! Cada pixel aceso do glifo 5×7 vira um retângulo. Isso evita atlas de fonte,
//! amostragem e blur, mantém o texto nítido em qualquer escala e — o ponto
//! principal — faz a rotação do painel girar as letras junto com o resto: a
//! geometria gira, uma textura alinhada aos eixos não.
//!
//! O shader é o `Flat` embutido, que multiplica a cor por um termo de luz. Os
//! vértices levam a normal **exatamente na direção da luz**, então o termo vale
//! `1.0` e a cor sai igual à pedida — sem shader próprio, sem arquivo extra
//! para instalar e sem depender de `assets/` estar no pacote.

use std::collections::BTreeMap;

use giochi_engine_3d::math3d::{Camera3D, Color3D, Transform3D, Vec3};
use giochi_engine_3d::mesh::Vertex;
use giochi_engine_3d::shader::BuiltinShader;
use giochi_engine_3d::{MeshHandle, RenderContext3D, Result3D, ShaderHandle};

use crate::tela::{Retangulo, Tela};

/// Distância da câmera ao plano de desenho.
///
/// Qualquer valor serve (a projeção sobre um plano z fixo é afim), mas um número
/// grande mantém o `far` folgado e evita perder precisão perto do plano próximo.
const DISTANCIA: f32 = 1000.0;

/// Direção da luz do shader `Flat` (a mesma constante do `flat.frag`).
///
/// A normal de todos os vértices é esta, normalizada: `dot(n, light) = 1`, o
/// fator de luz vira `0.35 + 0.65 = 1` e a cor chega à tela sem alteração.
fn direcao_da_luz() -> [f32; 3] {
    let (x, y, z) = (0.4f32, 0.9f32, 0.3f32);
    let comprimento = (x * x + y * y + z * z).sqrt();
    [x / comprimento, y / comprimento, z / comprimento]
}

/// Câmera que faz do plano z=0 um mapa de pixels do painel.
///
/// `half_height = DISTANCIA * tan(fov/2)`; com `tan(fov/2) = h / (2·DISTANCIA)`
/// o plano visível mede exatamente `h`, e a projeção em perspectiva sobre um
/// plano de z constante é a mesma transformação afim que uma ortográfica daria.
pub fn camera(fisica: (u32, u32)) -> Camera3D {
    let (largura, altura) = (fisica.0.max(1) as f32, fisica.1.max(1) as f32);
    let mut camera = Camera3D::from_parts(
        Vec3::new(0.0, 0.0, DISTANCIA),
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::UP,
    );
    camera.fov_y = 2.0 * (altura / (2.0 * DISTANCIA)).atan();
    camera.near_plane = 1.0;
    camera.far_plane = DISTANCIA * 2.0;
    camera.aspect = largura / altura;
    camera
}

/// Os quatro cantos no espaço do mundo, no sentido horário a partir do
/// superior esquerdo da tela.
///
/// O eixo y do GL sobe, o da tela desce: é aqui que a troca acontece, uma vez,
/// em vez de em cada desenho.
pub fn cantos(fisica: (u32, u32), r: &Retangulo) -> [[f32; 3]; 4] {
    let meia_largura = fisica.0 as f32 / 2.0;
    let meia_altura = fisica.1 as f32 / 2.0;
    let x0 = r.x as f32 - meia_largura;
    let x1 = (r.x + r.w) as f32 - meia_largura;
    let y0 = meia_altura - r.y as f32;
    let y1 = meia_altura - (r.y + r.h) as f32;
    [[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]]
}

/// Impressão digital do conteúdo de um grupo (FNV-1a sobre vértices e índices).
///
/// Compara bytes em vez de tentar prever o que mudou: o layout sabe onde cada
/// coisa está, mas um `if` por campo envelhece mal e um esquecido deixa texto
/// preso no ecrã.
fn impressao_de(vertices: &[Vertex], indices: &[u32]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for v in vertices {
        for valor in v.position.iter().chain(v.normal.iter()).chain(v.uv.iter()) {
            for byte in valor.to_bits().to_le_bytes() {
                h ^= u64::from(byte);
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
    }
    for indice in indices {
        for byte in indice.to_le_bytes() {
            h ^= u64::from(byte);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

fn cor(c: [u8; 3]) -> Color3D {
    Color3D::rgb(c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0)
}

struct Cena {
    marca: u64,
    fisica: (u32, u32),
    /// Um grupo por cor, com a impressão digital do conteúdo.
    ///
    /// A impressão é o que evita recriar malhas que não mudaram: numa pressão
    /// mudam a letra grande, a linha `AGORA`, o veredicto e a barra — o título,
    /// o rodapé e o mapa ficam iguais. Recriar os treze grupos custava **17 ms**
    /// no Mali-G31 do R35S; reaproveitar os que não mudaram é a diferença entre
    /// um quadro e meio e um quinto de quadro.
    grupos: Vec<Grupo>,
}

struct Grupo {
    cor: Color3D,
    impressao: u64,
    malha: MeshHandle,
}

/// Quem desenha a tela pela engine 3D.
pub struct Pintor {
    shader: ShaderHandle,
    cena: Option<Cena>,
    vertices: u64,
    desenhos: u32,
}

impl Pintor {
    pub fn novo(render: &mut RenderContext3D) -> Result3D<Self> {
        let shader = render.create_builtin_shader(BuiltinShader::Flat)?;
        Ok(Self { shader, cena: None, vertices: 0, desenhos: 0 })
    }

    /// Versão curta do motor, para o log.
    pub fn versao() -> String {
        format!("giochi-engine-3d {}", giochi_engine_3d::VERSION)
    }

    /// Quantos vértices a cena atual tem.
    pub fn vertices(&self) -> u64 {
        self.vertices
    }

    /// Quantos `draw` a cena atual gasta.
    pub fn desenhos(&self) -> u32 {
        self.desenhos
    }

    /// Reconstrói a cena se `marca`/`fisica` mudaram e desenha o quadro.
    pub fn desenhar(
        &mut self,
        render: &mut RenderContext3D,
        tela: &Tela,
        marca: u64,
    ) -> Result3D<u32> {
        let atualizada = match &self.cena {
            Some(cena) => cena.marca == marca && cena.fisica == tela.fisica,
            None => false,
        };
        if !atualizada {
            self.reconstruir(render, tela, marca)?;
        }

        let camera = camera(tela.fisica);
        let mut desenhos = 0;
        if let Some(cena) = &self.cena {
            for grupo in &cena.grupos {
                if render.draw_mesh_colored(
                    grupo.malha,
                    self.shader,
                    &Transform3D::IDENTITY,
                    &camera,
                    grupo.cor,
                )? {
                    desenhos += 1;
                }
            }
        }
        Ok(desenhos)
    }

    fn reconstruir(&mut self, render: &mut RenderContext3D, tela: &Tela, marca: u64) -> Result3D<()> {
        let normal = direcao_da_luz();
        let mut grupos: BTreeMap<[u8; 3], (Vec<Vertex>, Vec<u32>)> = BTreeMap::new();
        for retangulo in &tela.retangulos {
            let (vertices, indices) = grupos.entry(retangulo.cor).or_default();
            let base = vertices.len() as u32;
            for canto in cantos(tela.fisica, retangulo) {
                vertices.push(Vertex::new(canto, normal, [0.0, 0.0]));
            }
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }

        // Os grupos antigos passam a ser candidatos a reaproveitamento; o que
        // sobrar no fim é destruído.
        let mut antigos: Vec<Grupo> = self.cena.take().map(|c| c.grupos).unwrap_or_default();
        let mut cena = Cena { marca, fisica: tela.fisica, grupos: Vec::new() };
        self.vertices = 0;

        for (rgb, (vertices, indices)) in grupos {
            if vertices.is_empty() {
                continue;
            }
            let cor = cor(rgb);
            let impressao = impressao_de(&vertices, &indices);
            self.vertices += vertices.len() as u64;
            if let Some(posicao) = antigos.iter().position(|g| g.cor == cor && g.impressao == impressao) {
                cena.grupos.push(antigos.swap_remove(posicao));
            } else {
                let malha = render.create_mesh(&vertices, &indices)?;
                cena.grupos.push(Grupo { cor, impressao, malha });
            }
        }
        for grupo in antigos {
            render.destroy_mesh(grupo.malha);
        }

        self.desenhos = cena.grupos.len() as u32;
        self.cena = Some(cena);
        Ok(())
    }

    /// Liberta a malha e o shader antes de a janela desaparecer.
    pub fn liberar(&mut self, render: &mut RenderContext3D) {
        if let Some(cena) = self.cena.take() {
            for grupo in cena.grupos {
                render.destroy_mesh(grupo.malha);
            }
        }
        render.destroy_shader(self.shader);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn retangulo(x: i32, y: i32, w: i32, h: i32) -> Retangulo {
        Retangulo { x, y, w, h, cor: [1, 2, 3] }
    }

    #[test]
    fn o_centro_do_painel_e_a_origem_do_mundo() {
        let r = retangulo(315, 235, 10, 10);
        let [a, _, c, _] = cantos((640, 480), &r);
        assert_eq!(a, [-5.0, 5.0, 0.0]);
        assert_eq!(c, [5.0, -5.0, 0.0]);
    }

    #[test]
    fn o_canto_superior_esquerdo_tem_y_positivo() {
        // O eixo y do GL sobe e o da tela desce: trocar isto desenha a tela
        // inteira de cabeça para baixo, sem erro nenhum.
        let [a, _, _, _] = cantos((640, 480), &retangulo(0, 0, 1, 1));
        assert_eq!(a, [-320.0, 240.0, 0.0]);
    }

    #[test]
    fn o_retangulo_inteiro_cabe_no_plano_visivel() {
        // Os quatro cantos de um retângulo de tela cheia têm de estar dentro de
        // ±meia largura/altura, senão a projeção corta a borda.
        for fisica in [(640u32, 480u32), (1280, 720), (720, 1280)] {
            let r = retangulo(0, 0, fisica.0 as i32, fisica.1 as i32);
            for [x, y, _] in cantos(fisica, &r) {
                assert!(x.abs() <= fisica.0 as f32 / 2.0 + 0.001, "{fisica:?}: x={x}");
                assert!(y.abs() <= fisica.1 as f32 / 2.0 + 0.001, "{fisica:?}: y={y}");
            }
        }
    }

    #[test]
    fn a_camera_enquadra_a_altura_do_painel() {
        // `tan(fov/2) * DISTANCIA` é a meia altura visível: tem de ser metade
        // da altura do painel, senão o texto sai esticado ou cortado.
        for altura in [240u32, 480, 720, 1280] {
            let c = camera((altura, altura));
            let meia_altura = (c.fov_y / 2.0).tan() * DISTANCIA;
            assert!((meia_altura - altura as f32 / 2.0).abs() < 0.01, "{altura}: {meia_altura}");
        }
    }

    #[test]
    fn a_normal_aponta_para_a_luz_e_o_fator_vira_um() {
        let n = direcao_da_luz();
        let luz = {
            let (x, y, z) = (0.4f32, 0.9f32, 0.3f32);
            let l = (x * x + y * y + z * z).sqrt();
            [x / l, y / l, z / l]
        };
        let produto = n[0] * luz[0] + n[1] * luz[1] + n[2] * luz[2];
        assert!((produto - 1.0).abs() < 1e-6, "dot={produto}");
        assert!((n[0] * n[0] + n[1] * n[1] + n[2] * n[2] - 1.0).abs() < 1e-6, "normal não unitária");
    }

    #[test]
    fn a_impressao_distingue_conteudos_diferentes() {
        // Sem isto a malha de um texto seria reaproveitada para outro, e a tela
        // mostraria o botão anterior depois de premir o seguinte.
        let a = [Vertex::new([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0])];
        let b = [Vertex::new([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0])];
        let indices = [0u32, 1, 2];
        assert_ne!(impressao_de(&a, &indices), impressao_de(&b, &indices));
        assert_ne!(impressao_de(&a, &indices), impressao_de(&a, &[0, 2, 1]));
        assert_eq!(impressao_de(&a, &indices), impressao_de(&a, &indices));
    }

    #[test]
    fn a_cor_do_mapa_vai_de_0_a_1() {
        let c = cor([0, 128, 255]);
        assert_eq!((c.r, c.g, c.b, c.a), (0.0, 128.0 / 255.0, 1.0, 1.0));
    }
}
