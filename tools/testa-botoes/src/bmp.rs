//! Gravação de um quadro em BMP.
//!
//! Existe para iterar no layout no PC e para anexar uma prova a um relatório:
//! o framebuffer do aparelho não é legível por SSH de forma confiável, e um PNG
//! exigiria uma dependência (`libpng`/`image`) que este app não tem.
//!
//! O buffer do `glReadPixels` vem de baixo para cima, que é exactamente a ordem
//! das linhas de um BMP com altura positiva — a gravação não inverte nada.

/// Cabeçalho de 14 bytes + `BITMAPINFOHEADER` de 40.
const CABECALHO: usize = 54;
const BITS_POR_PIXEL: u32 = 32;

/// Grava `rgba` (linhas de baixo para cima, `RGBA8`) como BMP de 32 bpp.
pub fn escrever(caminho: &str, largura: u32, altura: u32, rgba: &[u8]) -> std::io::Result<()> {
    let esperado = largura as usize * altura as usize * 4;
    if largura == 0 || altura == 0 || rgba.len() != esperado {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!(
                "quadro {largura}x{altura} precisa de {esperado} bytes, vieram {}",
                rgba.len()
            ),
        ));
    }
    let tamanho_imagem = esperado as u32;
    let tamanho_arquivo = CABECALHO as u32 + tamanho_imagem;

    let mut bytes = Vec::with_capacity(tamanho_arquivo as usize);
    bytes.extend_from_slice(b"BM");
    bytes.extend_from_slice(&tamanho_arquivo.to_le_bytes());
    bytes.extend_from_slice(&0u16.to_le_bytes()); // reservado
    bytes.extend_from_slice(&0u16.to_le_bytes()); // reservado
    bytes.extend_from_slice(&(CABECALHO as u32).to_le_bytes());

    bytes.extend_from_slice(&40u32.to_le_bytes()); // tamanho do BITMAPINFOHEADER
    bytes.extend_from_slice(&(largura as i32).to_le_bytes());
    bytes.extend_from_slice(&(altura as i32).to_le_bytes()); // positivo = baixo para cima
    bytes.extend_from_slice(&1u16.to_le_bytes()); // planos
    bytes.extend_from_slice(&(BITS_POR_PIXEL as u16).to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    bytes.extend_from_slice(&tamanho_imagem.to_le_bytes());
    bytes.extend_from_slice(&2835i32.to_le_bytes()); // 72 dpi
    bytes.extend_from_slice(&2835i32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes()); // cores da paleta
    bytes.extend_from_slice(&0u32.to_le_bytes()); // cores importantes

    for pixel in rgba.chunks_exact(4) {
        bytes.push(pixel[2]);
        bytes.push(pixel[1]);
        bytes.push(pixel[0]);
        bytes.push(pixel[3]);
    }

    std::fs::write(caminho, bytes)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_cabecalho_diz_as_medidas_e_o_formato() {
        let rgba = vec![0u8; 8]; // 2 pixels x 4 canais
        let caminho = std::env::temp_dir().join("testa-botoes-cabecalho.bmp");
        escrever(caminho.to_str().unwrap(), 2, 1, &rgba).unwrap();
        let bytes = std::fs::read(&caminho).unwrap();
        assert_eq!(&bytes[0..2], b"BM");
        assert_eq!(u32::from_le_bytes(bytes[2..6].try_into().unwrap()), 54 + 8);
        assert_eq!(u32::from_le_bytes(bytes[10..14].try_into().unwrap()), 54);
        assert_eq!(i32::from_le_bytes(bytes[18..22].try_into().unwrap()), 2);
        assert_eq!(i32::from_le_bytes(bytes[22..26].try_into().unwrap()), 1);
        assert_eq!(u16::from_le_bytes(bytes[26..28].try_into().unwrap()), 1);
        assert_eq!(u16::from_le_bytes(bytes[28..30].try_into().unwrap()), 32);
        assert_eq!(bytes.len(), 54 + 8);
    }

    #[test]
    fn os_pixels_saem_em_bgra_na_ordem_das_linhas() {
        // RGBA na ordem do GL (baixo para cima): vermelho em baixo, azul em cima.
        let rgba = [255, 0, 0, 255, 0, 0, 255, 128];
        let caminho = std::env::temp_dir().join("testa-botoes-pixels.bmp");
        escrever(caminho.to_str().unwrap(), 2, 1, &rgba).unwrap();
        let bytes = std::fs::read(&caminho).unwrap();
        assert_eq!(&bytes[54..58], &[0, 0, 255, 255], "vermelho vira BGR");
        assert_eq!(&bytes[58..62], &[255, 0, 0, 128], "azul vira BGR com alfa");
    }

    #[test]
    fn tamanho_que_nao_bate_certo_e_erro() {
        let caminho = std::env::temp_dir().join("testa-botoes-tamanho.bmp");
        assert!(escrever(caminho.to_str().unwrap(), 4, 4, &[0u8; 4]).is_err());
        assert!(escrever(caminho.to_str().unwrap(), 0, 4, &[]).is_err());
    }
}
