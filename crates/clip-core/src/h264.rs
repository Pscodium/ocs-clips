//! H.264: do Annex-B que sai do encoder para o AVCC que o MP4 guarda.

const NAL_IDR: u8 = 5;
const NAL_SPS: u8 = 7;
const NAL_PPS: u8 = 8;
const NAL_AUD: u8 = 9;

/// O pacote é um keyframe (IDR)? Para no primeiro NAL de imagem, sem varrer o quadro inteiro.
pub fn is_keyframe(annex_b: &[u8]) -> bool {
    annex_b
        .windows(4)
        .filter(|w| w[..3] == [0, 0, 1])
        .map(|w| w[3] & 0x1f)
        .find(|nal| (1..=NAL_IDR).contains(nal))
        .is_some_and(|nal| nal == NAL_IDR)
}

/// SPS e PPS vigentes. Vão uma vez só no cabeçalho do MP4, não em cada quadro.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParameterSets {
    sps: Vec<u8>,
    pps: Vec<u8>,
}

impl ParameterSets {
    /// Conteúdo da caixa `avcC`, ou `None` se ainda não chegaram os dois.
    pub fn avcc_box(&self) -> Option<Vec<u8>> {
        let (&[_, profile, compatibility, level, ..], false) = (self.sps.as_slice(), self.pps.is_empty()) else {
            return None;
        };
        // 0xff: tamanhos de 4 bytes; 0xe1: um SPS.
        let mut out = vec![1, profile, compatibility, level, 0xff, 0xe1];
        out.extend((self.sps.len() as u16).to_be_bytes());
        out.extend(&self.sps);
        out.push(1);
        out.extend((self.pps.len() as u16).to_be_bytes());
        out.extend(&self.pps);
        // Perfis High exigem o formato de cor no fim: 4:2:0, 8 bits, sem SPS de extensão.
        if matches!(profile, 100 | 110 | 122 | 144) {
            out.extend([0xfd, 0xf8, 0xf8, 0]);
        }
        Some(out)
    }
}

/// Converte um quadro para AVCC em `out` (limpo antes) e devolve se é keyframe. SPS e PPS saem do
/// quadro e ficam em `sets`.
pub fn to_avcc(annex_b: &[u8], sets: &mut ParameterSets, out: &mut Vec<u8>) -> bool {
    out.clear();
    let mut keyframe = false;
    for nal in nals(annex_b) {
        match nal[0] & 0x1f {
            NAL_SPS => nal.clone_into(&mut sets.sps),
            NAL_PPS => nal.clone_into(&mut sets.pps),
            NAL_AUD => {}
            kind => {
                keyframe |= kind == NAL_IDR;
                out.extend((nal.len() as u32).to_be_bytes());
                out.extend(nal);
            }
        }
    }
    keyframe
}

/// NALs sem o código de início e sem os zeros finais, que pertencem ao código seguinte.
fn nals(annex_b: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = start_code(annex_b).map_or(&[][..], |i| &annex_b[i + 3..]);
    std::iter::from_fn(move || {
        while !rest.is_empty() {
            let end = start_code(rest).unwrap_or(rest.len());
            let nal = &rest[..end];
            rest = rest.get(end + 3..).unwrap_or_default();
            let length = nal.iter().rposition(|b| *b != 0).map_or(0, |last| last + 1);
            if length > 0 {
                return Some(&nal[..length]);
            }
        }
        None
    })
}

fn start_code(data: &[u8]) -> Option<usize> {
    data.windows(3).position(|w| w == [0, 0, 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[rustfmt::skip]
    fn annex_b_to_avcc() {
        // Códigos de 4 e de 3 bytes misturados, AUD, zeros finais e um 00 00 03 que não é código.
        let packet = [
            0, 0, 0, 1, 9, 0xf0,
            0, 0, 0, 1, 0x67, 100, 0, 42, 0xac,
            0, 0, 0, 1, 0x68, 0xee, 0x3c,
            0, 0, 1, 0x65, 1, 0, 0, 3, 2, 0, 0,
        ];
        let (mut sets, mut out) = (ParameterSets::default(), vec![9; 5]);
        assert!(to_avcc(&packet, &mut sets, &mut out));
        assert_eq!(out, [0, 0, 0, 6, 0x65, 1, 0, 0, 3, 2]);
        assert_eq!(sets.avcc_box().unwrap(), [
            1, 100, 0, 42, 0xff, 0xe1,
            0, 5, 0x67, 100, 0, 42, 0xac,
            1, 0, 3, 0x68, 0xee, 0x3c,
            0xfd, 0xf8, 0xf8, 0,
        ]);
        assert!(!to_avcc(&[0, 0, 1, 0x41, 7], &mut sets, &mut out));
        assert_eq!(out, [0, 0, 0, 2, 0x41, 7]);
    }
}
