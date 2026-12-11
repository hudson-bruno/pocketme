//! The sound out (feature `sound`): what the console's synthesiser makes,
//! 16-bit mono samples at 22,050 a second (`game_api::sound::RATE`).
//!
//! The board takes every sample it is handed, at once: the console makes
//! them by its own clock (simulated time), so the same run gives the same
//! sound, window or not. With no window the samples can be kept for a WAV
//! file (`--wav`) and are summed into a fingerprint. In the window they
//! are also queued for the PC's speakers (`window.rs` drains them).

use board_api::Audio;
use game_api::sound::RATE;

/// The desktop board's sound out.
#[derive(Debug, Default)]
pub struct SimAudio {
    /// Samples taken so far.
    pub taken: u64,
    /// The loudest sample so far.
    pub peak: u16,
    /// FNV-1a over every sample's two bytes (little-endian), in order.
    print: u64,
    /// Every sample, kept for `--wav` (`None`: not kept).
    pub kept: Option<Vec<i16>>,
    /// Samples for the speakers, not yet handed on (window only).
    pub live: Option<Vec<i16>>,
}

const FNV_START: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

impl SimAudio {
    /// The fingerprint of every sample taken so far (0 when none).
    pub fn fingerprint(&self) -> u64 {
        if self.taken == 0 { 0 } else { self.print }
    }

    /// Seconds of sound taken so far.
    pub fn seconds(&self) -> f64 {
        self.taken as f64 / f64::from(RATE)
    }
}

impl Audio for SimAudio {
    fn push(&mut self, samples: &[i16]) -> usize {
        if self.taken == 0 {
            self.print = FNV_START;
        }
        for &s in samples {
            for b in s.to_le_bytes() {
                self.print = (self.print ^ u64::from(b)).wrapping_mul(FNV_PRIME);
            }
            self.peak = self.peak.max(s.unsigned_abs());
        }
        self.taken += samples.len() as u64;
        if let Some(k) = &mut self.kept {
            k.extend_from_slice(samples);
        }
        if let Some(l) = &mut self.live {
            l.extend_from_slice(samples);
        }
        samples.len()
    }
}

/// Writes 16-bit mono samples as a WAV file at the console's rate.
pub fn save_wav(path: &std::path::Path, samples: &[i16]) -> std::io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let data = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fingerprint_follows_every_sample() {
        let mut a = SimAudio::default();
        assert_eq!(a.fingerprint(), 0);
        a.push(&[1, 2, 3]);
        let mut b = SimAudio::default();
        b.push(&[1, 2]);
        b.push(&[3]);
        assert_eq!(a.fingerprint(), b.fingerprint());
        b.push(&[0]);
        assert_ne!(a.fingerprint(), b.fingerprint());
        assert_eq!((b.taken, b.peak), (4, 3));
    }

    #[test]
    fn a_wav_file_has_its_header_and_samples() {
        let dir = std::env::temp_dir().join(format!("pocketme-wav-{}", std::process::id()));
        let path = dir.join("t.wav");
        save_wav(&path, &[0, -1, 32767]).unwrap();
        let b = std::fs::read(&path).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(b.len(), 44 + 6);
        assert_eq!(&b[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(b[24..28].try_into().unwrap()), RATE);
        assert_eq!(&b[44..], &[0, 0, 0xFF, 0xFF, 0xFF, 0x7F]);
    }
}
