//! App-Symbol: Zorro-Augenmaske auf Mac-typischer Kachel (per Code gezeichnet).

type P = (f32, f32);

/// Bänder am Hinterkopf zeichnen (aus: klarere Silhouette)
const RIBBONS: bool = false;

fn catmull(pts: &[P], samples: usize) -> Vec<P> {
    let n = pts.len();
    let mut out = Vec::with_capacity(n * samples);
    for i in 0..n {
        let p0 = pts[(i + n - 1) % n];
        let p1 = pts[i];
        let p2 = pts[(i + 1) % n];
        let p3 = pts[(i + 2) % n];
        for s in 0..samples {
            let t = s as f32 / samples as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let f = |a: f32, b: f32, c: f32, d: f32| 0.5 * ((2.0 * b) + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3);
            out.push((f(p0.0, p1.0, p2.0, p3.0), f(p0.1, p1.1, p2.1, p3.1)));
        }
    }
    out
}

fn inside(poly: &[P], x: f32, y: f32) -> bool {
    let mut c = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / (yj - yi) + xi) {
            c = !c;
        }
        j = i;
    }
    c
}

fn dist(poly: &[P], x: f32, y: f32) -> f32 {
    let mut best = f32::MAX;
    let n = poly.len();
    for i in 0..n {
        let (ax, ay) = poly[i];
        let (bx, by) = poly[(i + 1) % n];
        let (dx, dy) = (bx - ax, by - ay);
        let l = dx * dx + dy * dy;
        let t = if l > 0.0 { (((x - ax) * dx + (y - ay) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
        let (px, py) = (ax + t * dx - x, ay + t * dy - y);
        best = best.min(px * px + py * py);
    }
    best.sqrt()
}

/// Umriss der Maske (normiert, y nach unten)
fn mask_outline() -> Vec<P> {
    let pts: Vec<P> = vec![
        (-0.90, -0.13),
        (-0.62, -0.33),
        (-0.30, -0.36),
        (-0.08, -0.27),
        (0.0, -0.24),
        (0.08, -0.27),
        (0.30, -0.36),
        (0.62, -0.33),
        (0.90, -0.13),
        (0.70, 0.13),
        (0.42, 0.25),
        (0.17, 0.21),
        (0.06, 0.10),
        (0.0, 0.08),
        (-0.06, 0.10),
        (-0.17, 0.21),
        (-0.42, 0.25),
        (-0.70, 0.13),
    ];
    catmull(&pts, 14)
}

/// Bänder am Hinterkopf (zwei je Seite)
fn ribbons() -> Vec<Vec<P>> {
    let mut v = Vec::new();
    if !RIBBONS {
        return v;
    }
    for side in [-1.0f32, 1.0] {
        // (Länge, Grundneigung, Schwung, Breite)
        for (len, a, b, w) in [(0.40f32, 0.03f32, 0.05f32, 0.075f32), (0.32, 0.12, 0.10, 0.06)] {
            let start = (0.80 * side, -0.08);
            let mut left = Vec::new();
            let mut right = Vec::new();
            let steps = 32;
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let x = start.0 + side * (a * t + b * t * t);
                let y = start.1 + len * t;
                let width = w * (1.0 - t).powf(0.8) + 0.008;
                left.push((x - width * 0.5, y));
                right.push((x + width * 0.5, y));
            }
            right.reverse();
            left.extend(right);
            v.push(left);
        }
    }
    v
}

fn eye(x: f32, y: f32, side: f32) -> bool {
    // Mandelform, leicht nach aussen angehoben
    let cx = 0.335 * side;
    let cy = -0.05;
    let ang = 0.20 * side;
    let (dx, dy) = (x - cx, y - cy);
    let rx = dx * ang.cos() + dy * ang.sin();
    let ry = -dx * ang.sin() + dy * ang.cos();
    let a = 0.20;
    let b = 0.085;
    let k = 1.0 - (rx / a).powi(2);
    k > 0.0 && ry.abs() <= b * k * (1.0 + 0.25 * (rx * side / a))
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn hex(c: u32) -> [f32; 3] {
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

/// App-Symbol in beliebiger Grösse (RGBA).
pub fn app_icon(size: u32) -> Vec<u8> {
    let outline = mask_outline();
    let rib = ribbons();
    let s = size as f32;
    let ss = if size <= 64 { 4 } else if size <= 256 { 3 } else { 2 };
    let mut px = vec![0u8; (size * size * 4) as usize];
    let tile = 0.805; // Apple-Raster: Kachel ~ 824/1024
    for y in 0..size {
        for x in 0..size {
            let mut acc = [0f32; 4];
            for sy in 0..ss {
                for sx in 0..ss {
                    let fx = (x as f32 + (sx as f32 + 0.5) / ss as f32) / s * 2.0 - 1.0;
                    let fy = (y as f32 + (sy as f32 + 0.5) / ss as f32) / s * 2.0 - 1.0;
                    let (c, a) = sample(fx, fy, tile, &outline, &rib);
                    acc[0] += c[0] * a;
                    acc[1] += c[1] * a;
                    acc[2] += c[2] * a;
                    acc[3] += a;
                }
            }
            let n = (ss * ss) as f32;
            let a = acc[3] / n;
            let i = ((y * size + x) * 4) as usize;
            if a > 0.0 {
                px[i] = (acc[0] / acc[3] * 255.0).round().clamp(0.0, 255.0) as u8;
                px[i + 1] = (acc[1] / acc[3] * 255.0).round().clamp(0.0, 255.0) as u8;
                px[i + 2] = (acc[2] / acc[3] * 255.0).round().clamp(0.0, 255.0) as u8;
                px[i + 3] = (a * 255.0).round() as u8;
            }
        }
    }
    px
}

fn sample(fx: f32, fy: f32, tile: f32, outline: &[P], rib: &[Vec<P>]) -> ([f32; 3], f32) {
    // Kachel (Superellipse) mit weichem Schatten
    let (tx, ty) = (fx / tile, (fy + 0.0) / tile);
    let se = tx.abs().powf(5.0) + ty.abs().powf(5.0);
    if se > 1.0 {
        let (sx, sy) = (fx / tile, (fy - 0.03) / tile);
        let sh = sx.abs().powf(5.0) + sy.abs().powf(5.0);
        let a = ((1.12 - sh) / 0.12).clamp(0.0, 1.0) * 0.28;
        return ([0.0, 0.0, 0.0], a);
    }
    // Hintergrund: kräftiger Diagonalverlauf Mint → Türkis → Violett
    let t = (ty + 1.0) / 2.0;
    let d = ((tx * 0.55 + ty * 0.85) + 1.4) / 2.8;
    let mut c = if d < 0.5 {
        mix(hex(0x6BFAC6), hex(0x14B8E6), d / 0.5)
    } else {
        mix(hex(0x14B8E6), hex(0x6236F0), (d - 0.5) / 0.5)
    };
    // Lichtfleck oben links
    let glow = (1.0 - (((tx + 0.45) * 0.9).powi(2) + (ty + 0.7).powi(2)).sqrt() / 0.9).max(0.0);
    c = mix(c, [1.0, 1.0, 1.0], glow * 0.35);
    // Glanz oben, dunklerer Rand unten
    let edge = (se - 0.86).max(0.0) / 0.14;
    c = mix(c, [1.0, 1.0, 1.0], edge * 0.18 * (1.0 - t));
    c = mix(c, hex(0x2A1580), edge * 0.25 * t);

    // Maske in Kachelkoordinaten (etwas kleiner, mittig)
    let ms = 1.04;
    let (mx, my) = (tx / ms, (ty + 0.02) / ms);
    // Schatten unter der Maske
    let shadow_d = {
        let (sx, sy) = (mx, my - 0.09);
        if inside(outline, sx, sy) { 0.0 } else { dist(outline, sx, sy) }
    };
    let sh_a = (1.0 - shadow_d / 0.13).clamp(0.0, 1.0).powf(1.5) * 0.55;
    c = mix(c, hex(0x0B0630), sh_a);

    let in_rib = rib.iter().any(|r| inside(r, mx, my));
    if in_rib && !inside(outline, mx, my) {
        let shade = ((my + 0.1) * 0.6).clamp(0.0, 0.5);
        let rc = mix(hex(0x2A2F3A), hex(0x050608), shade + 0.3);
        return (rc, 1.0);
    }
    if inside(outline, mx, my) {
        let in_eye = eye(mx, my, -1.0) || eye(mx, my, 1.0);
        if in_eye {
            // Augen: leuchtendes Mint
            let ex = (mx.abs() - 0.335) / 0.2;
            let ey = (my + 0.05) / 0.085;
            let r = (ex * ex + ey * ey).sqrt().min(1.0);
            return (mix(hex(0xFFFFFF), hex(0x8FF5D6), r.powf(1.6)), 1.0);
        }
        // Maskenstoff: dunkel mit Glanz oben
        let d = dist(outline, mx, my);
        let top = ((-my + 0.36) / 0.62).clamp(0.0, 1.0);
        let mut mc = mix(hex(0x030405), hex(0x262B35), top.powf(2.0));
        // Glanzlinie
        let hl = (-(my + 0.24 - 0.04 * mx.abs()).powi(2) / 0.0025).exp() * (1.0 - mx.abs()).max(0.0);
        mc = mix(mc, hex(0x9AA5B8), hl * 0.6);
        // Kante leicht aufhellen
        let rim = (1.0 - d / 0.02).clamp(0.0, 1.0);
        mc = mix(mc, hex(0x3A4150), rim * 0.5);
        // Augenrand-Leuchten
        let near_eye = {
            let ex = (mx.abs() - 0.335) / 0.27;
            let ey = (my + 0.05) / 0.14;
            (1.0 - (ex * ex + ey * ey).sqrt()).max(0.0)
        };
        mc = mix(mc, hex(0x23C99A), near_eye * 0.25);
        return (mc, 1.0);
    }
    (c, 1.0)
}

/// Menüleisten-Symbol (Vorlage: schwarz + Transparenz), nur die Maskensilhouette.
pub fn template_icon(size: u32) -> Vec<u8> {
    let outline = mask_outline();
    let rib = ribbons();
    let s = size as f32;
    let ss = 4;
    let mut px = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let mut cov = 0.0;
            for sy in 0..ss {
                for sx in 0..ss {
                    let fx = ((x as f32 + (sx as f32 + 0.5) / ss as f32) / s * 2.0 - 1.0) / 0.98;
                    let fy = ((y as f32 + (sy as f32 + 0.5) / ss as f32) / s * 2.0 - 1.0) / 0.98 - 0.06;
                    let m = inside(&outline, fx, fy) && !eye(fx, fy, -1.0) && !eye(fx, fy, 1.0);
                    let r = !inside(&outline, fx, fy) && rib.iter().any(|r| inside(r, fx, fy));
                    if m || r {
                        cov += 1.0;
                    }
                }
            }
            let a = cov / (ss * ss) as f32;
            let i = ((y * size + x) * 4) as usize;
            px[i + 3] = (a * 255.0).round() as u8;
        }
    }
    px
}

pub fn save_png(path: &std::path::Path, size: u32, rgba: Vec<u8>) -> bool {
    image::RgbaImage::from_raw(size, size, rgba).map(|i| i.save(path).is_ok()).unwrap_or(false)
}
