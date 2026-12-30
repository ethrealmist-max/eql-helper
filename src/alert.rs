//! Loot alerts: a Windows notification popup and/or a soft chime.

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Debug)]
pub enum Sound {
    SoftChime,
    WindowsDing,
    None,
}

impl Sound {
    pub fn label(self) -> &'static str {
        match self {
            Sound::SoftChime => "Soft chime",
            Sound::WindowsDing => "Windows ding",
            Sound::None => "No sound",
        }
    }
}

/// Two gentle notes (C6 then E6) with a soft attack and quick fade, ~0.45 s, quiet.
#[allow(dead_code)]
pub fn chime_wav() -> Vec<u8> {
    chime_wav_vol(1.0)
}

pub fn chime_wav_vol(v: f32) -> Vec<u8> {
    synth(&[(1046.5, 0.0), (1318.5, 0.13)], 0.55, 9.0, 0.16 * v, false)
}

/// The "something's wrong" tone: three lower, falling notes (A5, F5, D5) with a reedy
/// timbre - clearly different from the loot chime, but not harsh.
#[allow(dead_code)]
pub fn problem_wav() -> Vec<u8> {
    problem_wav_vol(1.0)
}

pub fn problem_wav_vol(v: f32) -> Vec<u8> {
    synth(&[(880.0, 0.0), (698.5, 0.14), (587.3, 0.28)], 0.75, 6.0, 0.14 * v, true)
}

/// A sound at a volume (0..1; up to 2 = louder than the default). Windows sounds can't be made quieter.
pub fn play_at(sound: Sound, problem: bool, vol: f32) {
    if vol <= 0.01 || sound == Sound::None {
        return;
    }
    if sound == Sound::WindowsDing {
        if problem {
            play_problem(sound)
        } else {
            play(sound)
        }
        return;
    }
    #[cfg(windows)]
    {
        use std::sync::Mutex;
        #[link(name = "winmm")]
        extern "system" {
            fn PlaySoundW(sound: *const u8, module: isize, flags: u32) -> i32;
        }
        // keep the buffer alive while Windows plays it asynchronously
        static KEEP: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());
        let wav = if problem { problem_wav_vol(vol) } else { chime_wav_vol(vol) };
        if let Ok(mut k) = KEEP.lock() {
            k.push(wav);
            if k.len() > 4 {
                k.remove(0);
            }
            let w = k.last().unwrap();
            unsafe {
                PlaySoundW(w.as_ptr(), 0, 0x0001 | 0x0004 | 0x0002);
            }
        }
    }
    #[cfg(not(windows))]
    let _ = problem;
}

/// notes: (Hz, start s); reedy adds odd harmonics so it reads as a "warning" instead of a bell.
#[allow(dead_code)]
fn synth(notes: &[(f32, f32)], secs: f32, decay: f32, amp: f32, reedy: bool) -> Vec<u8> {
    let rate = 22_050u32;
    let len = (rate as f32 * secs) as usize;
    let mut samples = vec![0f32; len];
    let tau = 2.0 * std::f32::consts::PI;
    for &(freq, start) in notes {
        let s0 = (start * rate as f32) as usize;
        for i in s0..len {
            let t = (i - s0) as f32 / rate as f32;
            let attack = (t / 0.008).min(1.0);
            let env = attack * (-t * decay).exp();
            let w = if reedy {
                (tau * freq * t).sin() + 0.33 * (3.0 * tau * freq * t).sin() + 0.15 * (5.0 * tau * freq * t).sin()
            } else {
                // a touch of the octave makes it sound like a soft bell instead of a beep
                (tau * freq * t).sin() + 0.25 * (2.0 * tau * freq * t).sin()
            };
            samples[i] += amp * env * w;
        }
    }
    let data_len = (len * 2) as u32;
    let mut out = Vec::with_capacity(44 + len * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    out
}

/// The problem tone (or the Windows "exclamation" sound if you picked Windows sounds).
pub fn play_problem(sound: Sound) {
    #[cfg(windows)]
    {
        use std::sync::OnceLock;
        #[link(name = "winmm")]
        extern "system" {
            fn PlaySoundW(sound: *const u8, module: isize, flags: u32) -> i32;
        }
        #[link(name = "user32")]
        extern "system" {
            fn MessageBeep(kind: u32) -> i32;
        }
        static WAV: OnceLock<Vec<u8>> = OnceLock::new();
        match sound {
            Sound::SoftChime => {
                let wav = WAV.get_or_init(problem_wav);
                unsafe {
                    PlaySoundW(wav.as_ptr(), 0, 0x0001 | 0x0004 | 0x0002);
                }
            }
            Sound::WindowsDing => unsafe {
                MessageBeep(0x30); // MB_ICONEXCLAMATION
            },
            Sound::None => {}
        }
    }
    #[cfg(not(windows))]
    let _ = sound;
}

pub fn play(sound: Sound) {
    #[cfg(windows)]
    {
        use std::sync::OnceLock;
        #[link(name = "winmm")]
        extern "system" {
            fn PlaySoundW(sound: *const u8, module: isize, flags: u32) -> i32;
        }
        #[link(name = "user32")]
        extern "system" {
            fn MessageBeep(kind: u32) -> i32;
        }
        const SND_ASYNC: u32 = 0x0001;
        const SND_NODEFAULT: u32 = 0x0002;
        const SND_MEMORY: u32 = 0x0004;
        static WAV: OnceLock<Vec<u8>> = OnceLock::new();
        match sound {
            Sound::SoftChime => {
                let wav = WAV.get_or_init(chime_wav);
                unsafe {
                    PlaySoundW(wav.as_ptr(), 0, SND_ASYNC | SND_MEMORY | SND_NODEFAULT);
                }
            }
            Sound::WindowsDing => unsafe {
                MessageBeep(0x40); // MB_ICONINFORMATION: the gentle "asterisk" sound
            },
            Sound::None => {}
        }
    }
    #[cfg(not(windows))]
    let _ = sound;
}

/// Something worth telling you (a quest item looted, a step done, a timer...). It used to be a
/// Windows notification; now the newest few show on the in-game overlay instead (see recent()).
pub fn popup(title: String, body: String) {
    if let Ok(mut q) = NOTICES.lock() {
        q.push((crate::history::now_secs(), title, body));
        let n = q.len();
        if n > 20 {
            q.drain(..n - 20);
        }
    }
}

static NOTICES: std::sync::Mutex<Vec<(i64, String, String)>> = std::sync::Mutex::new(Vec::new());

/// The newest `n` notices, newest first: (when, title, text).
pub fn recent(n: usize) -> Vec<(i64, String, String)> {
    NOTICES.lock().map(|q| q.iter().rev().take(n).cloned().collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn problem_tone_is_valid_wav() {
        let w = problem_wav();
        assert_eq!(&w[0..4], b"RIFF");
        assert!(w.len() > 20_000);
    }

    #[test]
    fn chime_is_valid_wav() {
        let w = super::chime_wav();
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..12], b"WAVE");
        assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize + 8, w.len());
    }
}
