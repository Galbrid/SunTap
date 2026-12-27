//! Local playback reference and microphone handoff. This never cancels a task.
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU8, Ordering},
};
use std::time::{Duration, Instant};

const MIC: u8 = 1;
const SPEAKER: u8 = 2;
static OWNER: AtomicU8 = AtomicU8::new(0);
static REFERENCE: Mutex<Option<Arc<Clip>>> = Mutex::new(None);

pub struct Lease(u8);
impl Drop for Lease {
    fn drop(&mut self) {
        if self.0 == SPEAKER {
            REFERENCE.lock().unwrap().take();
        }
        // A barge-in may already have transferred ownership to the microphone.
        let _ = OWNER.compare_exchange(self.0, 0, Ordering::AcqRel, Ordering::Relaxed);
    }
}
fn claim(id: u8) -> Option<Lease> {
    OWNER
        .compare_exchange(0, id, Ordering::AcqRel, Ordering::Relaxed)
        .ok()
        .map(|_| Lease(id))
}
pub fn capture() -> Option<Lease> {
    claim(MIC)
}
pub fn playback() -> Option<Lease> {
    claim(SPEAKER)
}
pub fn speaking() -> bool {
    OWNER.load(Ordering::Acquire) == SPEAKER
}

struct Clip {
    start: Instant,
    samples: Vec<f32>,
}

pub fn set_reference(rate: usize, bytes: &[u8]) {
    let pcm: Vec<_> = bytes
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.)
        .collect();
    let samples = (0..pcm.len() * 8000 / rate)
        .map(|i| pcm[i * rate / 8000])
        .collect();
    *REFERENCE.lock().unwrap() = Some(Arc::new(Clip {
        start: Instant::now(),
        samples,
    }));
}

// Compare 32 ms of audio at 8 kHz, allowing for driver buffering and room delay.
// Normalization makes matching independent of volume and microphone polarity.
fn echo(frame: &[f32], reference: &[f32], elapsed: Duration) -> bool {
    let now = (elapsed.as_secs_f32() * 8000.) as usize;
    let start = now.saturating_sub(3600);
    let end = (now + 320).min(reference.len());
    if end <= start {
        return false;
    }
    let mut mic = [0.; 256];
    for (out, x) in mic.iter_mut().zip(frame.iter().step_by(2)) {
        *out = *x;
    }
    let power = mic.iter().map(|x| x * x).sum::<f32>();
    if power < 0.00001 {
        return false;
    }
    // A short coarse match avoids a full dot product at nearly all offsets.
    let probe = mic.iter().step_by(8).map(|x| x * x).sum::<f32>();
    for candidate in reference[start..end].windows(256) {
        let mut rough = 0.;
        let mut energy = 0.;
        for i in (0..256).step_by(8) {
            rough += mic[i] * candidate[i];
            energy += candidate[i] * candidate[i];
        }
        if rough * rough <= 0.10 * probe * energy {
            continue;
        }
        let mut dot = 0.;
        let mut norm = 0.;
        for i in 0..256 {
            dot += mic[i] * candidate[i];
            norm += candidate[i] * candidate[i];
        }
        if dot * dot > 0.22 * power * norm {
            return true;
        }
    }
    false
}

#[derive(Default)]
pub(crate) struct Overlap {
    consecutive: usize,
}
impl Overlap {
    pub fn is_echo(&self, frame: &[f32]) -> bool {
        let clip = REFERENCE.lock().unwrap().clone();
        clip.is_some_and(|c| echo(frame, &c.samples, c.start.elapsed()))
    }
    pub fn confirmed(&mut self, speech: bool) -> bool {
        self.consecutive = if speech { self.consecutive + 1 } else { 0 };
        self.consecutive >= 4
    }
    pub fn interrupt(&self) -> Option<Lease> {
        OWNER
            .compare_exchange(SPEAKER, MIC, Ordering::AcqRel, Ordering::Relaxed)
            .ok()
            .map(|_| Lease(MIC))
    }
}

#[test]
fn delayed_echo_is_distinct_from_different_speech() {
    let mut seed = 42u32;
    let reference: Vec<f32> = (0..8000)
        .map(|_| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed as i32) as f32 / 2147483648.
        })
        .collect();
    let frame: Vec<_> = (0..512).map(|i| -0.07 * reference[2400 + i / 2]).collect();
    assert!(echo(&frame, &reference, Duration::from_millis(480)));
    assert!(!echo(&frame, &reference, Duration::from_millis(200)));
    let mut gate = Overlap::default();
    for speech in [true, true, false, true, true, true] {
        assert!(!gate.confirmed(speech));
    }
    assert!(gate.confirmed(true));
}
