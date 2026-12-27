//! Sixteen Goertzel bands for the bar, independent of the recognition audio.
use std::f32::consts::TAU;
use std::sync::OnceLock;

pub fn bands(frame: &[f32]) -> [f32; 16] {
    static COEFF: OnceLock<[f32; 16]> = OnceLock::new();
    static WINDOW: OnceLock<[f32; 512]> = OnceLock::new();
    let coeff = COEFF.get_or_init(|| {
        std::array::from_fn(|i| {
            let hz = 125. * 2f32.powf(i as f32 / 3.);
            2. * (TAU * hz / 16000.).cos()
        })
    });
    let hann =
        WINDOW.get_or_init(|| std::array::from_fn(|i| 0.5 - 0.5 * (TAU * i as f32 / 511.).cos()));
    let mut a = [0.; 16];
    let mut b = [0.; 16];
    for (sample, w) in frame.iter().zip(hann) {
        let input = sample * w;
        for i in 0..16 {
            let v = input + coeff[i] * a[i] - b[i];
            b[i] = a[i];
            a[i] = v;
        }
    }
    std::array::from_fn(|i| {
        let energy = a[i] * a[i] + b[i] * b[i] - coeff[i] * a[i] * b[i];
        (energy.max(0.).sqrt() * 0.55).sqrt().min(1.)
    })
}

#[test]
fn pitch_moves_the_peak() {
    for (hz, peak) in [(250., 3), (1000., 9), (4000., 15)] {
        let frame: [f32; 512] =
            std::array::from_fn(|i| 0.01 * (TAU * hz * i as f32 / 16000.).sin());
        let levels = bands(&frame);
        assert!(levels[peak] > 0.7);
        assert!(levels[peak] > levels[(peak + 4) % 16] * 3.);
    }
    assert_eq!(bands(&[0.; 512]), [0.; 16]);
}
