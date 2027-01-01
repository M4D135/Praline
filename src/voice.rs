use std::{
    fs,
    path::{Path, PathBuf},
};

// The bundled meow is stereo PCM16 with a standard 44-byte WAV header.
// Keep the original format for NSSound and PlaySoundW. Never modify the source.
fn render(src: &[u8], female: bool) -> Option<Vec<u8>> {
    let head = src.get(..44)?;
    if &head[..4] != b"RIFF"
        || &head[8..16] != b"WAVEfmt "
        || head[16..24] != [16, 0, 0, 0, 1, 0, 2, 0]
        || head[32..36] != [4, 0, 16, 0]
        || &head[36..40] != b"data"
    {
        return None;
    }
    let frames = u32::from_le_bytes(head[40..].try_into().ok()?) as usize / 4;
    if frames < 2 || frames * 4 + 44 != src.len() {
        return None;
    }
    let (rate, gain) = if female { (1.16, 0.77) } else { (0.855, 0.98) };
    let n = ((frames - 1) as f64 / rate) as usize;
    let mut out = Vec::with_capacity(n * 4 + 44);
    out.extend_from_slice(head);
    out[4..8].copy_from_slice(&((36 + 4 * n) as u32).to_le_bytes());
    out[40..44].copy_from_slice(&((4 * n) as u32).to_le_bytes());
    for i in 0..n {
        let t = i as f64 * rate;
        for side in [0, 2] {
            let at = 44 + (t as usize) * 4 + side;
            let sample = |j| i16::from_le_bytes([src[j], src[j + 1]]) as f64;
            let value = sample(at) * (1. - t.fract()) + sample(at + 4) * t.fract();
            out.extend_from_slice(&((value * gain).round() as i16).to_le_bytes());
        }
    }
    Some(out)
}
pub fn prepare(root: &Path, dir: &Path) -> [PathBuf; 2] {
    let original = root.join("Sons/Miaou.wav");
    let source = fs::read(&original).ok();
    [false, true].map(|female| {
        let dest = dir.join(if female {
            "Miaou-clair.wav"
        } else {
            "Miaou-grave.wav"
        });
        let Some(data) = source.as_ref().and_then(|src| render(src, female)) else {
            return original.clone();
        };
        if fs::read(&dest).ok().as_ref() != Some(&data) && fs::write(&dest, data).is_err() {
            return original.clone();
        }
        dest
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pitch_and_gain() {
        let mut wav = vec![0; 44];
        wav[..4].copy_from_slice(b"RIFF");
        wav[8..16].copy_from_slice(b"WAVEfmt ");
        wav[16..24].copy_from_slice(&[16, 0, 0, 0, 1, 0, 2, 0]);
        wav[32..36].copy_from_slice(&[4, 0, 16, 0]);
        wav[36..40].copy_from_slice(b"data");
        wav[40..44].copy_from_slice(&400u32.to_le_bytes());
        for _ in 0..200 {
            wav.extend_from_slice(&1000i16.to_le_bytes());
        }
        let a = render(&wav, false).unwrap();
        let b = render(&wav, true).unwrap();
        assert!(a.len() > wav.len() && b.len() < wav.len());
        assert_eq!(&b[44..46], &770i16.to_le_bytes());
        assert_eq!(&a[44..46], &980i16.to_le_bytes());
        assert!(render(&wav[..49], false).is_none());
    }
}
