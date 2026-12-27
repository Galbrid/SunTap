//! Click-through light along the edges of the primary display.
//! Owned by the notch message loop. No desktop capture or full-screen bitmap.
use super::*;
use windows::Win32::UI::WindowsAndMessaging::{SM_CYSCREEN, SW_HIDE, WS_EX_TRANSPARENT};

const FRAME_TIME: Duration = Duration::from_millis(60);

#[derive(Clone, Copy)]
enum Edge {
    Top,
    Right,
    Bottom,
    Left,
}
const EDGES: [Edge; 4] = [Edge::Top, Edge::Right, Edge::Bottom, Edge::Left];

impl Edge {
    fn vertical(self) -> bool {
        matches!(self, Self::Right | Self::Left)
    }
    fn rect(self, w: u32, h: u32, d: u32) -> (u32, u32, u32, u32) {
        match self {
            Self::Top => (0, 0, w, d),
            Self::Right => (w - d, 0, d, h),
            Self::Bottom => (0, h - d, w, d),
            Self::Left => (0, 0, d, h),
        }
    }
}

fn depth(w: u32, h: u32, scale: f32) -> u32 {
    ((56. * scale).round() as u32).min(108).min(w.min(h) / 6)
}

// Smooth, deterministic noise. Adjacent columns share the same knots.
fn noise(x: f32) -> f32 {
    let knot = |i: i32| {
        let mut h = (i as u32).wrapping_mul(0x9e3779b9);
        h = (h ^ (h >> 16)).wrapping_mul(0x85ebca6b);
        ((h ^ (h >> 13)) >> 8) as f32 / 8388608. - 1.
    };
    let i = x.floor();
    let f = x - i;
    let a = knot(i as i32);
    a + (knot(i as i32 + 1) - a) * f * f * (3. - 2. * f)
}

#[inline]
fn plume(x: f32) -> f32 {
    let a = (1. - x * x).max(0.);
    a * a * a
}

// Each column combines a diffuse apricot haze, two drifting folds of smoke
// and a narrow golden filament. Time translates the noise instead of flashing it.
fn paint(img: &mut Pixmap, edge: Edge, time: f32, energy: f32) {
    let (width, height) = (img.width() as usize, img.height() as usize);
    let (length, d) = if edge.vertical() {
        (height, width)
    } else {
        (width, height)
    };
    let step = 56. / d as f32;
    let data = img.data_mut();
    for i in 0..length {
        let along = if matches!(edge, Edge::Bottom | Edge::Left) {
            length - 1 - i
        } else {
            i
        };
        let x = along as f32 * step + edge as u8 as f32 * 2371.;
        let u = x - time * 30.;
        let v = x + time * 18.;
        let drift = noise(u / 173.) * 0.65 + noise(v / 89.) * 0.35;
        let fold = noise(u / 46.) * 0.65 + noise(v / 22.) * 0.35;
        let spark = noise(u / 10.) * 0.72 + noise(u / 3.8) * 0.28;
        let hot = (0.54 + 0.42 * drift + 0.19 * fold + 0.12 * energy).clamp(0., 1.);
        let arc = (3.7 + 2.1 * drift + 2.2 * fold + 1.35 * spark).max(0.8);
        let cloud = 12. + 7. * fold + 5. * drift;
        let veil = 17. + 9. * noise(v / 87.) + 4. * noise(u / 26.);
        let spread = 1. / (29. + 17. * hot + 5. * fold);
        let hue = 0.5 + 0.5 * (x * 0.009 - time * 0.63).sin();
        for j in 0..d {
            let y = (j as f32 + 0.5) * step;
            let haze = plume(y * spread);
            let smoke = plume((y - cloud) * 0.063) * 0.58 + plume((y - veil) * 0.083) * 0.42;
            let filament = plume((y - arc) * 0.69);
            let bloom = plume((y - arc) * 0.132);
            let rim = plume(y * 0.38);
            let a = (haze * (0.095 + 0.23 * hot)
                + smoke * (0.035 + 0.135 * hot)
                + bloom * 0.24
                + filament * (0.12 + 0.29 * hot)
                + rim * 0.47)
                .min(1.);
            let light = filament * 0.86 + rim * 0.36;
            let green = (96. + 63. * hue + 23. * hot + 79. * light).min(244.);
            let blue = 20. + 21. * hue + 105. * light + 20. * smoke;
            let pixel = match edge {
                Edge::Top => j * width + i,
                Edge::Bottom => (height - 1 - j) * width + i,
                Edge::Left => i * width + j,
                Edge::Right => i * width + width - 1 - j,
            };
            // tiny-skia and UpdateLayeredWindow both require premultiplied pixels.
            let alpha = (255. * a + 0.5) as u8;
            data[pixel * 4..pixel * 4 + 4].copy_from_slice(&[
                alpha,
                (green * a) as u8,
                (blue * a) as u8,
                alpha,
            ]);
        }
    }
}

struct Strip {
    hwnd: HWND,
    image: Pixmap,
    edge: Edge,
    x: i32,
    y: i32,
}

impl Strip {
    fn create(edge: Edge, w: u32, h: u32, d: u32) -> Result<Self> {
        let (x, y, width, height) = edge.rect(w, h, d);
        let image = Pixmap::new(width, height).ok_or_else(|| anyhow!("Invalid glow dimensions"))?;
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_NOACTIVATE
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST,
                w!("STATIC"),
                w!("SunTapBeta Edge"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                GetModuleHandleW(None)?,
                None,
            )?
        };
        Ok(Self {
            hwnd,
            image,
            edge,
            x: x as i32,
            y: y as i32,
        })
    }
}
impl Drop for Strip {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

#[derive(Default)]
pub(super) struct Frame {
    strips: Vec<Strip>,
    size: (u32, u32, u32),
    last: Option<Instant>,
    time: f32,
    strength: f32,
    failed: bool,
}

fn approach(value: f32, target: f32, dt: f32) -> f32 {
    let delta = target - value;
    value + delta.clamp(-dt * 2.1, dt * 3.4)
}

impl Frame {
    // Returns whether to keep the timer alive, including the final fade.
    pub(super) fn update(&mut self, bar: HWND, scale: f32, target: f32, energy: f32) -> bool {
        if self.failed || (target == 0. && self.strength == 0.) {
            return false;
        }
        let now = Instant::now();
        let dt = self
            .last
            .map(|t| now.duration_since(t))
            .unwrap_or(FRAME_TIME);
        if dt < FRAME_TIME {
            return true;
        }
        self.last = Some(now);
        let dt = dt.as_secs_f32().min(0.1);
        self.strength = approach(self.strength, target, dt);
        if self.strength <= 0. {
            for strip in &self.strips {
                unsafe {
                    let _ = ShowWindow(strip.hwnd, SW_HIDE);
                }
            }
            self.last = None;
            return false;
        }
        let w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(0) as u32;
        let h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(0) as u32;
        let d = depth(w, h, scale);
        if d == 0 {
            return true;
        }
        if self.size != (w, h, d) {
            self.strips.clear();
            for edge in EDGES {
                match Strip::create(edge, w, h, d) {
                    Ok(strip) => self.strips.push(strip),
                    Err(err) => {
                        tracing::warn!("Edge glow unavailable: {err}");
                        self.strips.clear();
                        self.failed = true;
                        return false;
                    }
                }
            }
            self.size = (w, h, d);
        }
        self.time += dt * (1. + energy * 0.65);
        let alpha = (self.strength * 255.).round() as u8;
        for strip in &mut self.strips {
            paint(&mut strip.image, strip.edge, self.time, energy);
            super::present_behind(strip.hwnd, bar, strip.x, strip.y, &strip.image, alpha);
        }
        true
    }
}

// Use the production renderer for visual inspection without starting speech or an agent.
pub(crate) fn preview(rgba: Vec<u8>, w: u32, h: u32, scale: f32, path: &str) -> Result<()> {
    let size = tiny_skia::IntSize::from_wh(w, h).ok_or_else(|| anyhow!("Invalid preview size"))?;
    let mut scene =
        Pixmap::from_vec(rgba, size).ok_or_else(|| anyhow!("Invalid preview surface"))?;
    let d = depth(w, h, scale);
    let mut paint_layer = |img: &Pixmap, x: u32, y: u32| {
        scene.draw_pixmap(
            x as i32,
            y as i32,
            img.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    };
    for edge in EDGES {
        let (x, y, width, height) = edge.rect(w, h, d);
        let mut img = Pixmap::new(width, height).unwrap();
        paint(&mut img, edge, 3.1, 0.5);
        paint_layer(&img, x, y);
    }
    if let Some(bar) = super::paint_bar(0., scale, &[0.; 16], true, false, false, false, 0.) {
        paint_layer(&bar, (w - bar.width()) / 2, (7. * scale) as u32);
    }
    scene.save_png(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges_fade_to_transparent_and_leave_the_center_clear() {
        for (w, h, scale) in [(1920, 1080, 1.25), (3840, 2160, 2.), (600, 400, 1.)] {
            let d = depth(w, h, scale);
            for edge in EDGES {
                let (x, y, width, height) = edge.rect(w, h, d);
                assert!(x + width <= w && y + height <= h);
                assert!(x > w / 2 || x + width <= w / 2 || y > h / 2 || y + height <= h / 2);
                let mut img = Pixmap::new(width, height).unwrap();
                paint(&mut img, edge, 1.1, 0.9);
                let (outer, inner) = match edge {
                    Edge::Top => ((width / 2, 0), (width / 2, height - 1)),
                    Edge::Right => ((width - 1, height / 2), (0, height / 2)),
                    Edge::Bottom => ((width / 2, height - 1), (width / 2, 0)),
                    Edge::Left => ((0, height / 2), (width - 1, height / 2)),
                };
                assert!(img.pixel(outer.0, outer.1).unwrap().alpha() > 140);
                assert_eq!(img.pixel(inner.0, inner.1).unwrap().alpha(), 0);
                assert!(
                    img.data()
                        .chunks_exact(4)
                        .all(|p| p[..3].iter().all(|&c| c <= p[3]))
                );
            }
        }
    }

    #[test]
    fn fade_reverses_and_stops_at_zero() {
        let mut value = approach(0., 1., 0.065);
        assert!(value > 0. && value < 1.);
        value = approach(value, 0., 0.065);
        assert!(value > 0.);
        for _ in 0..10 {
            value = approach(value, 0., 0.065);
        }
        assert_eq!(value, 0.);
    }
}
