use image::{Rgb, RgbImage};

use crate::{analysis::mean_wind_speed, wrg::WrgDataset};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeatmapMetric {
    MeanWindSpeed,
    PowerDensity,
    WeibullA,
    WeibullK,
}

impl HeatmapMetric {
    pub fn label(self) -> &'static str {
        match self {
            Self::MeanWindSpeed => "Mean wind speed",
            Self::PowerDensity => "Wind power density",
            Self::WeibullA => "Weibull A",
            Self::WeibullK => "Weibull K",
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Self::MeanWindSpeed | Self::WeibullA => "m/s",
            Self::PowerDensity => "W/m²",
            Self::WeibullK => "—",
        }
    }

    pub fn value(self, point: &crate::wrg::GridPoint) -> f64 {
        match self {
            Self::MeanWindSpeed => mean_wind_speed(point),
            Self::PowerDensity => point.power_density,
            Self::WeibullA => point.weibull_a,
            Self::WeibullK => point.weibull_k,
        }
    }
}

/// Writes a PNG heatmap. The first WRG row (lowest Y) is drawn at the bottom,
/// so northing increases upward in the displayed image.
pub fn render_heatmap(
    dataset: &WrgDataset,
    metric: HeatmapMetric,
    output: impl AsRef<std::path::Path>,
) -> anyhow::Result<()> {
    let nx = dataset.header.nx;
    let ny = dataset.header.ny;
    let scale = (1200usize / nx.max(ny)).clamp(1, 4);
    let width = nx * scale;
    let height = ny * scale;

    let values: Vec<f64> = dataset.points.iter().map(|p| metric.value(p)).collect();
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let range = (max - min).max(1e-12);

    let mut image = RgbImage::new(width as u32, height as u32);
    for screen_row in 0..ny {
        let data_row = ny - 1 - screen_row;
        for col in 0..nx {
            let index = data_row * nx + col;
            let t = ((values[index] - min) / range).clamp(0.0, 1.0);
            let color = color_ramp(t);
            for dy in 0..scale {
                for dx in 0..scale {
                    image.put_pixel(
                        (col * scale + dx) as u32,
                        (screen_row * scale + dy) as u32,
                        color,
                    );
                }
            }
        }
    }

    image.save(output)?;
    Ok(())
}

fn color_ramp(t: f64) -> Rgb<u8> {
    // Navy -> cyan -> yellow -> red.
    let stops = [
        (0.00, [25.0, 45.0, 130.0]),
        (0.35, [30.0, 160.0, 210.0]),
        (0.68, [245.0, 220.0, 70.0]),
        (1.00, [190.0, 35.0, 35.0]),
    ];
    for pair in stops.windows(2) {
        let (a_t, a) = pair[0];
        let (b_t, b) = pair[1];
        if t <= b_t {
            let f = ((t - a_t) / (b_t - a_t)).clamp(0.0, 1.0);
            return Rgb([
                (a[0] + (b[0] - a[0]) * f) as u8,
                (a[1] + (b[1] - a[1]) * f) as u8,
                (a[2] + (b[2] - a[2]) * f) as u8,
            ]);
        }
    }
    Rgb([190, 35, 35])
}
