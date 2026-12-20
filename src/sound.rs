//! Original short stereo cues. The pan follows the gates in desktop space.
use crate::World;
use std::f32::consts::{FRAC_PI_2, TAU};
unsafe extern "C" {
    fn rp_sound_enabled() -> bool;
    fn rp_play(bytes: *const u8, length: usize);
}
impl World {
    pub fn cue(&self, entry: usize, transfer: bool) {
        if self.demo || !unsafe { rp_sound_enabled() } {
            return;
        }
        let left = self.screens.iter().map(|s| s.frame.x).fold(0., f32::min);
        let right = self
            .screens
            .iter()
            .map(|s| s.frame.x + s.frame.w)
            .fold(1., f32::max);
        let pans = self
            .gates
            .map(|g| ((g.x - left) / (right - left)).clamp(0.06, 0.94));
        let end = if transfer { 1 - entry } else { entry };
        let data = wave(pans[entry], pans[end], entry == 1, transfer);
        unsafe {
            rp_play(data.as_ptr(), data.len());
        }
    }
}

pub(crate) fn wave(from: f32, to: f32, amber: bool, transfer: bool) -> Vec<u8> {
    const RATE: u32 = 24000;
    let frames = if transfer { 10080u32 } else { 5520u32 };
    let size = frames * 4;
    let mut wav = Vec::with_capacity((size + 44) as usize);
    wav.extend(b"RIFF");
    wav.extend((size + 36).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend([1, 0, 2, 0]);
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 4).to_le_bytes());
    wav.extend([4, 0, 16, 0]);
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    let mut phase = 0.;
    let mut noise = 0.;
    let mut seed = 79u32;
    for i in 0..frames {
        let t = i as f32 / (frames - 1) as f32;
        let mix = t * t * (3. - 2. * t);
        let pan = (from + (to - from) * mix) * FRAC_PI_2;
        let pitch = if amber { 196. } else { 293.66 };
        let hz = if transfer {
            pitch * (0.43 + 2.7 * (t - 0.58).powi(2))
        } else {
            pitch * (0.65 + 0.9 * mix)
        };
        phase += TAU * hz / RATE as f32;
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        noise += 0.12 * ((seed >> 8) as f32 / 8388608. - 1. - noise);
        let tone = phase.sin() + 0.33 * (phase * 2.01).sin() + 0.18 * (phase * 3.5).sin();
        let envelope = (t * 19.).min(1.) * (1. - t).powi(2);
        let sample = (tone + noise * 1.7) * envelope * 5700.;
        for gain in [pan.cos(), pan.sin()] {
            wav.extend(((sample * gain) as i16).to_le_bytes());
        }
    }
    wav
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stereo_sweep_fades_and_changes_sides() {
        let wav = wave(0.1, 0.9, false, true);
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(wav.len(), 44 + 10080 * 4);
        let samples = wav[44..].as_chunks::<4>().0;
        assert_eq!(samples[0], [0; 4]);
        assert_eq!(samples.last(), Some(&[0; 4]));
        let energy = |range: std::ops::Range<usize>, channel: usize| {
            samples[range]
                .iter()
                .map(|px| i16::from_le_bytes([px[channel], px[channel + 1]]).unsigned_abs() as u64)
                .sum::<u64>()
        };
        assert!(energy(0..3000, 0) > energy(0..3000, 2));
        assert!(energy(7000..10080, 0) < energy(7000..10080, 2));
    }
}
