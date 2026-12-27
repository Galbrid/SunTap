//! Original, cached Rune artwork. Only the reveal and layout animate.
use rune::{El, Pixels, el};
use std::sync::OnceLock;
use tiny_skia::{Color, Paint, PathBuilder, Pixmap, Stroke, Transform, GradientStop, Point, LinearGradient, SpreadMode};

fn pixels(canvas: Pixmap) -> Pixels {
    let rgba = canvas.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    }).collect();
    Pixels::from_rgba(canvas.width(), canvas.height(), rgba)
}

/// Panoramic illustration for Home. The left bank doubles as the greeting background.
pub fn daybreak() -> El {
    static LANDSCAPE: OnceLock<Pixels> = OnceLock::new();
    let image = LANDSCAPE.get_or_init(|| {
        let mut scene = Pixmap::new(2100, 440).unwrap();
        let mut p = Paint::default();
        let rgb = |r, g, b| Color::from_rgba8(r, g, b, 255);
        let rect = |x, y, w, h| tiny_skia::Rect::from_xywh(x, y, w, h).unwrap();
        let grad =
            |a, b, stops| LinearGradient::new(a, b, stops, SpreadMode::Pad, Transform::identity()).unwrap();
        let pt = Point::from_xy;
        let stop = GradientStop::new;
        p.shader = grad(
            pt(0., 0.),
            pt(0., 310.),
            vec![stop(0., rgb(255, 187, 114)), stop(1., rgb(255, 235, 163))],
        );
        scene.fill_rect(rect(0., 0., 2100., 440.), &p, Transform::identity(), None);
        let fill = |scene: &mut Pixmap, path: &tiny_skia::Path, p: &Paint| {
            scene.fill_path(path, p, tiny_skia::FillRule::Winding, Transform::identity(), None)
        };
        for (r, a) in [(360., 32), (271., 54), (184., 88), (131., 255)] {
            p.set_color_rgba8(255, 253, 217, a);
            fill(&mut scene, &PathBuilder::from_circle(1580., 220., r).unwrap(), &p);
        }
        for (x, y, w) in [
            (1020., 111., 300.),
            (1775., 96., 400.),
            (1670., 147., 275.),
            (1050., 175., 350.),
        ] {
            p.set_color_rgba8(255, 250, 227, 137);
            let mut cloud = PathBuilder::new();
            cloud.move_to(x, y);
            cloud.cubic_to(x + w * 0.24, y - 24., x + w * 0.37, y + 7., x + w * 0.53, y - 9.);
            cloud.quad_to(x + w * 0.75, y - 29., x + w, y);
            cloud.close();
            fill(&mut scene, &cloud.finish().unwrap(), &p);
        }
        for (x, y, size) in [(1360., 86., 20.), (1423., 55., 14.), (1300., 61., 11.)] {
            let mut bird = PathBuilder::new();
            bird.move_to(x - size, y - size * 0.33);
            bird.quad_to(x - size * 0.32, y - size * 0.3, x, y + size * 0.29);
            bird.quad_to(x + size * 0.24, y - size * 0.45, x + size, y - size * 0.58);
            p.set_color(rgb(151, 76, 42));
            scene.stroke_path(
                &bird.finish().unwrap(),
                &p,
                &Stroke {
                    width: 3.6,
                    line_cap: tiny_skia::LineCap::Round,
                    ..Default::default()
                },
                Transform::identity(),
                None,
            );
        }
        for (c, points) in [
            (
                rgb(255, 190, 92),
                [
                    (0., 238.),
                    (904., 174.),
                    (1150., 224.),
                    (1350., 173.),
                    (1570., 295.),
                    (1830., 184.),
                    (2099., 227.),
                ],
            ),
            (
                rgb(252, 158, 67),
                [
                    (0., 235.),
                    (882., 188.),
                    (1170., 266.),
                    (1275., 233.),
                    (1530., 300.),
                    (1740., 253.),
                    (2100., 141.),
                ],
            ),
            (
                rgb(238, 128, 57),
                [
                    (0., 320.),
                    (985., 198.),
                    (1170., 258.),
                    (1290., 272.),
                    (1460., 312.),
                    (1740., 289.),
                    (2100., 222.),
                ],
            ),
        ] {
            let mut ridge = PathBuilder::new();
            ridge.move_to(0., 440.);
            for (x, y) in points {
                ridge.line_to(x, y);
            }
            ridge.line_to(2100., 440.);
            ridge.close();
            p.set_color(c);
            fill(&mut scene, &ridge.finish().unwrap(), &p);
        }
        p.shader = grad(
            pt(0., 310.),
            pt(0., 440.),
            vec![stop(0., rgb(255, 224, 133)), stop(1., rgb(255, 161, 78))],
        );
        scene.fill_rect(rect(0., 310., 2100., 130.), &p, Transform::identity(), None);
        p.set_color_rgba8(255, 250, 206, 196);
        for i in 0..15 {
            let w = 45. + (i * 79 % 145) as f32;
            scene.fill_rect(
                rect(
                    1580. - w / 2. + (i as f32 * 5.).sin() * 34.,
                    310. + i as f32 * 9.,
                    w,
                    4.,
                ),
                &p,
                Transform::identity(),
                None,
            );
        }
        for (side, c) in [(false, rgb(217, 95, 47)), (true, rgb(160, 68, 39))] {
            let mut bank = PathBuilder::new();
            if side {
                bank.move_to(2100., 212.);
                bank.cubic_to(1980., 312., 1850., 275., 1635., 440.);
            } else {
                bank.move_to(0., 167.);
                bank.cubic_to(1170., 158., 1170., 376., 1560., 440.);
            }
            bank.line_to(if side { 2100. } else { 0. }, 440.);
            bank.close();
            p.set_color(c);
            fill(&mut scene, &bank.finish().unwrap(), &p);
            for i in 0..42 {
                let f = i as f32 / 41.;
                let x = if side { 1750. + f * 350. } else { 979. + f * 370. };
                let y = if side { 400. - f * 147. } else { 316. + f * 94. };
                let h = (25. + (i * 59 % 87) as f32) * if side { f + 0.2 } else { 1.2 - f };
                let mut tree = PathBuilder::new();
                tree.move_to(x, y - h);
                tree.line_to(x + h * 0.22, y + 10.);
                tree.line_to(x - h * 0.22, y + 10.);
                tree.close();
                fill(&mut scene, &tree.finish().unwrap(), &p);
            }
        }
        p.shader = grad(
            pt(500., 0.),
            pt(1270., 0.),
            vec![
                stop(0., rgb(255, 240, 204)),
                stop(1., Color::from_rgba8(255, 240, 204, 0)),
            ],
        );
        scene.fill_rect(rect(0., 0., 2100., 440.), &p, Transform::identity(), None);
        pixels(scene)
    });
    el().w_full()
        .aspect_ratio(5.)
        .min_h(185.)
        .max_h(340.)
        .pixels(image)
}

/// A golden hour landscape, cached at 2x for the setup panel.
pub fn sunrise() -> El { sunrise_at(400.) }

pub fn sunrise_at(w:f32) -> El {
    static ART: OnceLock<Pixels> = OnceLock::new();
    let img = ART.get_or_init(|| {
        let mut pic = Pixmap::new(800, 920).unwrap();
        let mut paint = Paint::default();
        let rgb = |r,g,b| Color::from_rgba8(r,g,b,255);
        let mut gradient = |a,b,y0,y1| {
            paint.shader = LinearGradient::new(Point::from_xy(0.,y0), Point::from_xy(0.,y1),
                vec![GradientStop::new(0.,a), GradientStop::new(1.,b)], SpreadMode::Pad, Transform::identity()).unwrap();
            paint.clone()
        };
        let sky = gradient(rgb(255,222,155),rgb(255,247,214),0.,660.);
        pic.fill_rect(tiny_skia::Rect::from_xywh(0.,0.,800.,920.).unwrap(), &sky, Transform::identity(), None);
        let mut solid = Paint::default();
        solid.set_color_rgba8(255,255,245,135);
        for r in [250.,320.,395.,480.] {
            let ring = PathBuilder::from_circle(400.,403.,r).unwrap();
            pic.stroke_path(&ring,&solid,&Stroke{width:2.,..Default::default()},Transform::identity(),None);
        }
        for i in 0..68 {
            let a = i as f32 * std::f32::consts::TAU / 68.;
            let to = if i%2==0 {292.} else {275.};
            let mut ray = PathBuilder::new();
            ray.move_to(400.+a.cos()*264.,403.+a.sin()*264.);
            ray.line_to(400.+a.cos()*to,403.+a.sin()*to);
            pic.stroke_path(&ray.finish().unwrap(),&solid,&Stroke{width:3.,..Default::default()},Transform::identity(),None);
        }
        solid.set_color_rgba8(255,255,246,230);
        pic.fill_path(&PathBuilder::from_circle(400.,403.,221.).unwrap(), &solid, tiny_skia::FillRule::Winding, Transform::identity(),None);
        let mark = Pixmap::decode_png(include_bytes!(concat!(env!("OUT_DIR"), "/suntap.png"))).unwrap();
        pic.draw_pixmap(0,0,mark.as_ref(),&tiny_skia::PixmapPaint::default(),Transform::from_translate(272.,275.),None);
        for (x,y,r) in [(118.,210.,19.),(661.,170.,30.),(615.,106.,10.),(710.,520.,15.),(197.,559.,14.)] {
            let mut star = PathBuilder::new();
            star.move_to(x,y-r);
            star.quad_to(x,y,x+r,y); star.quad_to(x,y,x,y+r);
            star.quad_to(x,y,x-r,y); star.quad_to(x,y,x,y-r);
            pic.fill_path(&star.finish().unwrap(), &solid, tiny_skia::FillRule::Winding, Transform::identity(),None);
        }
        for (y,l,m,n,end,c,d) in [
            (488.,555.,762.,550.,535.,rgb(255,215,109),rgb(255,230,165)),
            (650.,738.,514.,646.,680.,rgb(255,183,58),rgb(255,220,105)),
            (718.,592.,870.,686.,625.,rgb(255,151,35),rgb(255,185,51)),
            (836.,955.,633.,779.,792.,rgb(251,116,29),rgb(255,164,44)),
            (798.,694.,1004.,845.,820.,rgb(239,83,22),rgb(255,127,23)),
        ] {
            let mut hill = PathBuilder::new();
            hill.move_to(0.,y);
            hill.cubic_to(240.,l,470.,m,800.,n);
            hill.line_to(800.,920.); hill.line_to(0.,920.); hill.close();
            pic.fill_path(&hill.finish().unwrap(),&gradient(c,d,end-80.,920.),tiny_skia::FillRule::Winding,Transform::identity(),None);
        }
        pixels(pic)
    });
    el().size(w,w*1.15).pixels(img)
}
