use crate::wrg::GridPoint;

/// Mean speed of a Weibull distribution: A * Gamma(1 + 1/K).
pub fn weibull_mean(a: f64, k: f64) -> f64 {
    if a <= 0.0 || k <= 0.0 {
        return 0.0;
    }
    a * gamma(1.0 + 1.0 / k)
}

pub fn mean_wind_speed(point: &GridPoint) -> f64 {
    weibull_mean(point.weibull_a, point.weibull_k)
}

/// Weibull probability density at wind speed v (m/s).
pub fn weibull_pdf(v: f64, a: f64, k: f64) -> f64 {
    if v < 0.0 || a <= 0.0 || k <= 0.0 {
        return 0.0;
    }
    let ratio = v / a;
    if v == 0.0 && k < 1.0 {
        return 0.0;
    }
    (k / a) * ratio.powf(k - 1.0) * (-(ratio.powf(k))).exp()
}

/// Power density of one Weibull population: 0.5 * rho * E[V^3].
pub fn weibull_power_density(a: f64, k: f64, air_density: f64) -> f64 {
    if a <= 0.0 || k <= 0.0 || air_density <= 0.0 {
        return 0.0;
    }
    0.5 * air_density * a.powi(3) * gamma(1.0 + 3.0 / k)
}

/// Sector-frequency-weighted power density using the sector Weibull parameters.
pub fn sector_weighted_power_density(point: &GridPoint, air_density: f64) -> f64 {
    point
        .sectors
        .iter()
        .map(|sector| {
            sector.frequency
                * weibull_power_density(sector.weibull_a, sector.weibull_k, air_density)
        })
        .sum()
}

/// Lanczos approximation of the Gamma function (g=7, n=9).
/// Accurate enough for positive Weibull arguments used by this application.
fn gamma(z: f64) -> f64 {
    const COEFFS: [f64; 9] = [
        0.99999999999980993,
        676.5203681218851,
        -1259.1392167224028,
        771.32342877765313,
        -176.61502916214059,
        12.507343278686905,
        -0.13857109526572012,
        9.9843695780195716e-6,
        1.5056327351493116e-7,
    ];

    if z < 0.5 {
        return std::f64::consts::PI
            / ((std::f64::consts::PI * z).sin() * gamma(1.0 - z));
    }

    let z = z - 1.0;
    let mut x = COEFFS[0];
    for (i, coefficient) in COEFFS.iter().enumerate().skip(1) {
        x += coefficient / (z + i as f64);
    }
    let t = z + 7.5;
    (2.0 * std::f64::consts::PI).sqrt() * t.powf(z + 0.5) * (-t).exp() * x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weibull_rayleigh_mean_is_reasonable() {
        // For K=2, mean is A * Gamma(1.5) ~= 0.8862269 * A.
        let mean = weibull_mean(10.0, 2.0);
        assert!((mean - 8.862269).abs() < 1e-5);
    }

    #[test]
    fn pdf_is_non_negative() {
        for i in 0..100 {
            assert!(weibull_pdf(i as f64 * 0.2, 9.0, 2.1) >= 0.0);
        }
    }
}
