use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use crate::gfx::{Gfx, Surface};

fn alpha(c: D2D1_COLOR_F, a: f32) -> D2D1_COLOR_F { D2D1_COLOR_F { r: c.r, g: c.g, b: c.b, a: c.a * a } }

pub fn play(s: &mut Surface, _g: &mut Gfx, cx: f32, cy: f32, z: f32, c: D2D1_COLOR_F) {
    s.fill_polygon(_g, &[(cx - z * 0.30, cy - z * 0.46), (cx + z * 0.46, cy), (cx - z * 0.30, cy + z * 0.46)], c);
}

pub fn pause(s: &mut Surface, _g: &mut Gfx, cx: f32, cy: f32, z: f32, c: D2D1_COLOR_F) {
    let w = z * 0.26; let h = z * 0.86; let gap = z * 0.20;
    s.fill_round(cx - gap - w, cy - h / 2.0, w, h, 1.2, c);
    s.fill_round(cx + gap, cy - h / 2.0, w, h, 1.2, c);
}

pub fn next(s: &mut Surface, g: &mut Gfx, cx: f32, cy: f32, z: f32, c: D2D1_COLOR_F) {
    let z = z * 0.9;
    s.fill_polygon(g, &[(cx - z * 0.50, cy - z * 0.42), (cx + z * 0.22, cy - z * 0.02), (cx - z * 0.50, cy + z * 0.42)], c);
    s.fill_round(cx + z * 0.28, cy - z * 0.44, z * 0.18, z * 0.88, 1.2, c);
}

pub fn prev(s: &mut Surface, g: &mut Gfx, cx: f32, cy: f32, z: f32, c: D2D1_COLOR_F) {
    let z = z * 0.9;
    s.fill_polygon(g, &[(cx + z * 0.50, cy - z * 0.42), (cx - z * 0.22, cy - z * 0.02), (cx + z * 0.50, cy + z * 0.42)], c);
    s.fill_round(cx - z * 0.46, cy - z * 0.44, z * 0.18, z * 0.88, 1.2, c);
}

pub fn close(s: &mut Surface, _g: &mut Gfx, cx: f32, cy: f32, z: f32, c: D2D1_COLOR_F) {
    let r = z * 0.36;
    s.line(cx - r, cy - r, cx + r, cy + r, 1.5, c);
    s.line(cx + r, cy - r, cx - r, cy + r, 1.5, c);
}

pub fn chevron_down(s: &mut Surface, _g: &mut Gfx, cx: f32, cy: f32, z: f32, c: D2D1_COLOR_F) {
    let r = z * 0.32;
    s.stroke_polyline(_g, &[(cx - r, cy - r * 0.5), (cx, cy + r * 0.5), (cx + r, cy - r * 0.5)], false, 1.4, c);
}

pub fn chevron_up(s: &mut Surface, _g: &mut Gfx, cx: f32, cy: f32, z: f32, c: D2D1_COLOR_F) {
    let r = z * 0.32;
    s.stroke_polyline(_g, &[(cx - r, cy + r * 0.5), (cx, cy - r * 0.5), (cx + r, cy + r * 0.5)], false, 1.4, c);
}

pub fn chevron_left(s: &mut Surface, _g: &mut Gfx, cx: f32, cy: f32, z: f32, c: D2D1_COLOR_F) {
    let r = z * 0.32;
    s.stroke_polyline(_g, &[(cx + r * 0.5, cy - r), (cx - r * 0.5, cy), (cx + r * 0.5, cy + r)], false, 1.4, c);
}

pub fn chevron_right(s: &mut Surface, _g: &mut Gfx, cx: f32, cy: f32, z: f32, c: D2D1_COLOR_F) {
    let r = z * 0.32;
    s.stroke_polyline(_g, &[(cx - r * 0.5, cy - r), (cx + r * 0.5, cy), (cx - r * 0.5, cy + r)], false, 1.4, c);
}

pub fn repeat(s: &mut Surface, g: &mut Gfx, cx: f32, cy: f32, z: f32, mode: i32, c: D2D1_COLOR_F) {
    // mode: 0 = off (dim), 2 = all, 1 = one
    let col = if mode == 0 { alpha(c, 0.5) } else { c };
    let w = z * 0.36; let h = z * 0.26;
    // top arrow
    s.stroke_polyline(g, &[(cx - w * 0.8, cy - h), (cx + w, cy - h)], false, 1.6, col);
    s.stroke_polyline(g, &[(cx + w - 3.0, cy - h - 3.0), (cx + w, cy - h), (cx + w - 3.0, cy - h + 3.0)], false, 1.6, col);
    // bottom arrow
    s.stroke_polyline(g, &[(cx + w * 0.8, cy + h), (cx - w, cy + h)], false, 1.6, col);
    s.stroke_polyline(g, &[(cx - w + 3.0, cy + h - 3.0), (cx - w, cy + h), (cx - w + 3.0, cy + h + 3.0)], false, 1.6, col);
    // side connectors
    s.stroke_polyline(g, &[(cx + w, cy - h), (cx + w + 1.5, cy - h), (cx + w + 1.5, cy - 1.0), (cx + w, cy - 1.0)], false, 1.4, col);
    s.stroke_polyline(g, &[(cx - w, cy + h), (cx - w - 1.5, cy + h), (cx - w - 1.5, cy + 1.0), (cx - w, cy + 1.0)], false, 1.4, col);
    if mode == 1 {
        s.line(cx, cy - 3.6, cx, cy + 3.6, 1.7, col);
        s.line(cx - 1.8, cy - 1.9, cx, cy - 3.6, 1.5, col);
    }
}

pub fn shuffle(s: &mut Surface, g: &mut Gfx, cx: f32, cy: f32, z: f32, on: bool, c: D2D1_COLOR_F) {
    let col = if on { c } else { alpha(c, 0.5) };
    let x0 = cx - z * 0.42; let x1 = cx - z * 0.18; let x2 = cx + z * 0.2; let x3 = cx + z * 0.42;
    let y0 = cy - z * 0.28; let y1 = cy + z * 0.28;
    s.stroke_polyline(g, &[(x0, y0), (x1, y0), (x2, y1), (x3, y1)], false, 1.6, col);
    s.stroke_polyline(g, &[(x3 - 3.2, y1 - 3.0), (x3, y1), (x3 - 3.2, y1 + 3.0)], false, 1.6, col);
    s.stroke_polyline(g, &[(x0, y1), (x1, y1), (x2, y0), (x3, y0)], false, 1.6, col);
    s.stroke_polyline(g, &[(x3 - 3.2, y0 - 3.0), (x3, y0), (x3 - 3.2, y0 + 3.0)], false, 1.6, col);
}

pub fn speaker(s: &mut Surface, g: &mut Gfx, cx: f32, cy: f32, z: f32, level: f32, muted: bool, c: D2D1_COLOR_F) {
    let x = cx - z * 0.46; let y = cy;
    let cone = z * 0.2;
    s.fill_round(x, y - z * 0.14, z * 0.2, z * 0.28, 1.0, c);
    s.fill_polygon(g, &[(x + z * 0.16, y - z * 0.14), (x + z * 0.44, y - z * 0.38), (x + z * 0.44, y + z * 0.38), (x + z * 0.16, y + z * 0.14)], c);
    if muted {
        s.line(cx + z * 0.08, cy - z * 0.2, cx + z * 0.42, cy + z * 0.2, 1.5, c);
        s.line(cx + z * 0.42, cy - z * 0.2, cx + z * 0.08, cy + z * 0.2, 1.5, c);
    } else {
        let _ = cone;
        let arcs = if level < 0.34 { 1 } else if level < 0.67 { 2 } else { 3 };
        for i in 0..arcs {
            let r = z * (0.24 + 0.2 * i as f32);
            let ox = cx + z * 0.02;
            let mut pts = Vec::new();
            for j in 0..=10 {
                let a = -0.75 + 1.5 * (j as f32 / 10.0);
                pts.push((ox + a.cos() * r, cy + a.sin() * r));
            }
            s.stroke_polyline(g, &pts, false, 1.4, c);
        }
    }
}

fn arc_points(cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32, segs: usize) -> Vec<(f32, f32)> {
    (0..=segs).map(|i| {
        let t = i as f32 / segs as f32;
        let a = a0 + (a1 - a0) * t;
        (cx + a.cos() * rx, cy + a.sin() * ry)
    }).collect()
}

pub fn lock(s: &mut Surface, g: &mut Gfx, cx: f32, cy: f32, z: f32, locked: bool, c: D2D1_COLOR_F) {
    let bw = z * 0.62;
    let bh = z * 0.44;
    let bx = cx - bw / 2.0;
    let by = cy - bh * 0.08;
    let sw = (z * 0.075).clamp(1.4, 1.9);
    // Clean rounded lock body
    s.fill_round(bx, by, bw, bh, z * 0.12, alpha(c, 0.12));
    s.stroke_round(bx, by, bw, bh, z * 0.12, sw, c);
    // Centered keyhole
    let ky = by + bh * 0.44;
    s.fill_circle(cx, ky, z * 0.068, c);
    s.line(cx, ky, cx, by + bh * 0.68, sw * 0.85, c);
    // Symmetrical shackle
    let rx = bw * 0.28;
    let ry = z * 0.20;
    if locked {
        let arch_y = by - ry * 0.55;
        let mut pts = vec![(cx - rx, by + 0.4), (cx - rx, arch_y)];
        pts.extend(arc_points(cx, arch_y, rx, ry * 0.85, std::f32::consts::PI, std::f32::consts::TAU, 16));
        pts.push((cx + rx, by + 0.4));
        s.stroke_polyline(g, &pts, false, sw, c);
    } else {
        // Unlocked: same clean arch, lifted slightly with left leg open
        let arch_y = by - ry * 0.92;
        let mut pts = vec![(cx - rx, arch_y + ry * 0.25), (cx - rx, arch_y)];
        pts.extend(arc_points(cx, arch_y, rx, ry * 0.85, std::f32::consts::PI, std::f32::consts::TAU, 16));
        pts.push((cx + rx, by + 0.4));
        s.stroke_polyline(g, &pts, false, sw, c);
    }
}

pub fn music_note(s: &mut Surface, g: &mut Gfx, cx: f32, cy: f32, z: f32, c: D2D1_COLOR_F) {
    let w = z * 0.14; let h = z * 0.56;
    let x = cx - z * 0.28;
    s.fill_round(x + z * 0.16, cy - h * 0.62, w, h, w / 2.0, c);
    s.fill_round(x + z * 0.56, cy - h * 0.62, w, h, w / 2.0, c);
    s.fill_polygon(g, &[(x + z * 0.16, cy - h * 0.62), (x + z * 0.56 + w, cy - h * 0.62 - z * 0.08), (x + z * 0.56 + w, cy - h * 0.62 + z * 0.12), (x + z * 0.16, cy - h * 0.62 + z * 0.18)], c);
    s.fill_circle(x + z * 0.08, cy + h * 0.34, z * 0.14, c);
    s.fill_circle(x + z * 0.48, cy + h * 0.32, z * 0.14, c);
}

pub fn gear(s: &mut Surface, g: &mut Gfx, cx: f32, cy: f32, z: f32, c: D2D1_COLOR_F) {
    let r = z * 0.34;
    s.stroke_circle(cx, cy, r, 1.5, c);
    s.fill_circle(cx, cy, z * 0.10, c);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.0;
        s.line(cx + a.cos() * (r + 1.0), cy + a.sin() * (r + 1.0), cx + a.cos() * (r + 3.6), cy + a.sin() * (r + 3.6), 1.7, c);
    }
    let _ = g;
}

pub fn sun(s: &mut Surface, _g: &mut Gfx, cx: f32, cy: f32, z: f32, c: D2D1_COLOR_F) {
    let r = z * 0.22;
    s.stroke_circle(cx, cy, r, 1.5, c);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.0;
        s.line(
            cx + a.cos() * (r + 2.1),
            cy + a.sin() * (r + 2.1),
            cx + a.cos() * (r + 4.3),
            cy + a.sin() * (r + 4.3),
            1.4,
            c,
        );
    }
}
