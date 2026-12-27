pub mod capture;
pub mod ffi;
pub mod resampler;
pub mod silero;
pub mod steerer;
pub mod vad;

pub use capture::{list_input_devices, probe_microphone, VoiceEngine, VoiceUiState};
pub use ffi::TranscribeEngine;
pub use resampler::Resampler16k;
pub use silero::{SileroVad, VadEngine};
pub use steerer::{IncrementalWordSteerer, SteerDecision};
pub use vad::SimpleVad;

pub use steerer::next_session;

pub mod duplex;
mod spectrum;

/// Raise quiet inputs for the speech detector. Back off immediately on peaks,
/// recover slowly, and leave the recognizer's PCM and noise floor untouched.
#[derive(Default)]
pub struct DetectorGain(f32);
impl DetectorGain {
    pub fn frame(&mut self, pcm: &[f32]) -> [f32;512] {
        let peak = pcm.iter().fold(0f32, |a,x| a.max(x.abs()));
        let target = (0.12/peak.max(0.001)).clamp(1.,8.);
        self.0 = if self.0==0. { target } else { target.min(self.0+0.35) };
        let mut out = [0.;512];
        for (dst,src) in out.iter_mut().zip(pcm) { *dst = (src*self.0).clamp(-1.,1.); }
        out
    }
}

#[test]
fn no_mic_feedback_and_bounded_gain() {
    let speech = duplex::capture().unwrap();
    assert!(duplex::playback().is_none());
    drop(speech);
    let _audio = duplex::playback().unwrap();
    assert!(duplex::capture().is_none());
    let handoff = duplex::Overlap::default().interrupt().unwrap();
    drop(_audio);
    assert!(!duplex::speaking());
    assert!(duplex::playback().is_none());
    drop(handoff);
    let mut gain=DetectorGain::default();
    assert_eq!(gain.frame(&[0.;512]),[0.;512]);
    assert!(gain.frame(&[0.001;512])[0] > 0.005);
    assert_eq!(gain.frame(&[0.9;512])[0],0.9);
}
