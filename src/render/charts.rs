use image::{Rgb, RgbImage};

use crate::{analysis::weibull_pdf, wrg::GridPoint};

const BG: Rgb<u8> = Rgb([250, 251, 253]);
const AXIS: Rgb<u8> = Rgb([65, 75, 90]);
const BLUE: Rgb<u8> = Rgb([35, 115, 190]);
const GRID: Rgb<u8> = Rgb([220, 225, 232]);

pub fn render_wind_rose(
    point: &GridPoint,
    output: impl AsRef<std::path::Path>,
) -> anyhow::Result<()> {
    let size = 640u32;
    let mut img = RgbImage::from_pixel(size, size, BG);
    let center = (size as f64 / 2.0, size as f64 / 2.0);
    let outer = 245.0;

    for ring in [0.25, 0.5, 0.75, 1.0] {
        draw_circle(&mut img, center.0, center.1, outer * ring, GRID);
    }
    for angle in (0..360).step_by(45) {
        let rad = (angle as f64).to_radians();
        draw_line(
            &mut img,
            center.0,
            center.1,
            center.0 + rad.sin() * outer,
            center.1 - rad.cos() * outer,
            GRID,
        );
    }

    let max_frequency = point
        .sectors
        .iter()
        .map(|s| s.frequency)
        .fold(0.0_f64, f64::max)
        .max(1e-9);

    let half_width = std::f64::consts::PI / point.sectors.len() as f64 * 0.82;
    for sector in &point.sectors {
        let radius = outer * (sector.frequency / max_frequency).sqrt();
        let angle = sector.direction_deg.to_radians();
        let left = angle - half_width;
        let right = angle + half_width;
        let p1 = (center.0 + left.sin() * radius, center.1 - left.cos() * radius);
        let p2 = (center.0 + right.sin() * radius, center.1 - right.cos() * radius);
        fill_triangle(&mut img, center, p1, p2, BLUE);
    }

    draw_circle(&mut img, center.0, center.1, 4.0, AXIS);
    img.save(output)?;
    Ok(())
}

pub fn render_weibull_chart(
    point: &GridPoint,
    output: impl AsRef<std::path::Path>,
) -> anyhow::Result<()> {
    let width = 720u32;
    let height = 420u32;
    let mut img = RgbImage::from_pixel(width, height, BG);

    let left = 65.0;
    let right = 690.0;
    let top = 28.0;
    let bottom = 365.0;
    let max_v = (point.weibull_a * 3.0).max(15.0);
    let max_pdf = (0..300)
        .map(|i| weibull_pdf(max_v * i as f64 / 299.0, point.weibull_a, point.weibull_k))
        .fold(0.0_f64, f64::max)
        .max(1e-9);

    for i in 0..=5 {
        let y = top + (bottom - top) * i as f64 / 5.0;
        draw_line(&mut img, left, y, right, y, GRID);
    }
    draw_line(&mut img, left, top, left, bottom, AXIS);
    draw_line(&mut img, left, bottom, right, bottom, AXIS);

    let mut previous: Option<(f64, f64)> = None;
    for i in 0..300 {
        let v = max_v * i as f64 / 299.0;
        let pdf = weibull_pdf(v, point.weibull_a, point.weibull_k);
        let x = left + (right - left) * v / max_v;
        let y = bottom - (bottom - top) * pdf / max_pdf;
        if let Some((px, py)) = previous {
            draw_line(&mut img, px, py, x, y, BLUE);
        }
        previous = Some((x, y));
    }

    img.save(output)?;
    Ok(())
}

fn draw_line(img: &mut RgbImage, x0: f64, y0: f64, x1: f64, y1: f64, color: Rgb<u8>) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as usize;
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        put(img, x0 + dx * t, y0 + dy * t, color);
    }
}

fn draw_circle(img: &mut RgbImage, cx: f64, cy: f64, radius: f64, color: Rgb<u8>) {
    let steps = (radius * 8.0).ceil() as usize;
    for i in 0..steps {
        let angle = std::f64::consts::TAU * i as f64 / steps.max(1) as f64;
        put(img, cx + radius * angle.cos(), cy + radius * angle.sin(), color);
    }
}

fn fill_triangle(
    img: &mut RgbImage,
    a: (f64, f64),
    b: (f64, f64),
    c: (f64, f64),
    color: Rgb<u8>,
) {
    let min_x = a.0.min(b.0).min(c.0).floor().max(0.0) as u32;
    let max_x = a.0.max(b.0).max(c.0).ceil().min(img.width() as f64 - 1.0) as u32;
    let min_y = a.1.min(b.1).min(c.1).floor().max(0.0) as u32;
    let max_y = a.1.max(b.1).max(c.1).ceil().min(img.height() as f64 - 1.0) as u32;

    let sign = |p1: (f64, f64), p2: (f64, f64), p3: (f64, f64)| {
        (p1.0 - p3.0) * (p2.1 - p3.1) - (p2.0 - p3.0) * (p1.1 - p3.1)
    };

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let p = (x as f64 + 0.5, y as f64 + 0.5);
            let d1 = sign(p, a, b);
            let d2 = sign(p, b, c);
            let d3 = sign(p, c, a);
            let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
            let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
            if !(has_neg && has_pos) {
                img.put_pixel(x, y, color);
            }
        }
    }
}

fn put(img: &mut RgbImage, x: f64, y: f64, color: Rgb<u8>) {
    if x.is_finite() && y.is_finite() && x >= 0.0 && y >= 0.0
        && x < img.width() as f64 && y < img.height() as f64
    {
        img.put_pixel(x.round() as u32, y.round() as u32, color);
    }
}
