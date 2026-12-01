use std::{
    fs,
    path::{Path, PathBuf},
};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum WrgError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("line {line}: {message}")]
    InvalidLine { line: usize, message: String },
    #[error("invalid WRG header: {0}")]
    InvalidHeader(String),
    #[error("grid has {actual} points, but header declares {expected}")]
    PointCount { expected: usize, actual: usize },
    #[error("coordinate mismatch at point {index}: expected ({expected_x}, {expected_y}), got ({actual_x}, {actual_y})")]
    CoordinateMismatch {
        index: usize,
        expected_x: f64,
        expected_y: f64,
        actual_x: f64,
        actual_y: f64,
    },
}

#[derive(Debug, Clone)]
pub struct WrgHeader {
    pub nx: usize,
    pub ny: usize,
    pub x_origin: f64,
    pub y_origin: f64,
    pub cell_size: f64,
}

#[derive(Debug, Clone)]
pub struct WindSector {
    /// Direction-sector frequency as a fraction in [0, 1].
    pub frequency: f64,
    /// Weibull scale parameter in m/s.
    pub weibull_a: f64,
    /// Weibull shape parameter (dimensionless).
    pub weibull_k: f64,
    /// Assumed sector centre, clockwise from north.
    pub direction_deg: f64,
}

#[derive(Debug, Clone)]
pub struct GridPoint {
    pub x: f64,
    pub y: f64,
    pub elevation: f64,
    pub height_agl: f64,
    pub weibull_a: f64,
    pub weibull_k: f64,
    pub power_density: f64,
    pub sectors: Vec<WindSector>,
}

#[derive(Debug, Clone)]
pub struct WrgDataset {
    pub source_path: Option<PathBuf>,
    pub header: WrgHeader,
    /// Row-major order: x changes fastest, then y.
    /// Point index = row * nx + column.
    pub points: Vec<GridPoint>,
}

impl WrgDataset {
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, WrgError> {
        let path = path.as_ref();
        let text = fs::read_to_string(path)?;
        let mut dataset = Self::parse(&text)?;
        dataset.source_path = Some(path.to_path_buf());
        Ok(dataset)
    }

    pub fn parse(text: &str) -> Result<Self, WrgError> {
        let mut lines = text.lines().enumerate().filter(|(_, line)| !line.trim().is_empty());

        let (header_line_no, header_line) = lines
            .next()
            .ok_or_else(|| WrgError::InvalidHeader("file is empty".into()))?;

        let h: Vec<&str> = header_line.split_whitespace().collect();
        if h.len() != 5 {
            return Err(WrgError::InvalidHeader(format!(
                "expected 5 fields, found {}",
                h.len()
            )));
        }

        let nx = parse_header::<usize>(h[0], "nx")?;
        let ny = parse_header::<usize>(h[1], "ny")?;
        let x_origin = parse_header::<f64>(h[2], "x_origin")?;
        let y_origin = parse_header::<f64>(h[3], "y_origin")?;
        let cell_size = parse_header::<f64>(h[4], "cell_size")?;

        if nx == 0 || ny == 0 || !cell_size.is_finite() || cell_size <= 0.0 {
            return Err(WrgError::InvalidHeader(
                "nx, ny and cell_size must be positive".into(),
            ));
        }

        let expected = nx
            .checked_mul(ny)
            .ok_or_else(|| WrgError::InvalidHeader("nx * ny overflows usize".into()))?;

        let mut points = Vec::with_capacity(expected);
        for (line_index, line) in lines {
            let line_no = line_index + 1;
            let tokens: Vec<&str> = line.split_whitespace().collect();

            if tokens.len() < 8 {
                return Err(WrgError::InvalidLine {
                    line: line_no,
                    message: format!("expected at least 8 fields, found {}", tokens.len()),
                });
            }

            // In this WRG flavour, the first token is concatenated:
            // "GridPoint" + X coordinate, with no separating whitespace.
            let x_text = tokens[0].strip_prefix("GridPoint").ok_or_else(|| {
                WrgError::InvalidLine {
                    line: line_no,
                    message: format!("expected first field to start with GridPoint, got {:?}", tokens[0]),
                }
            })?;

            let x = parse_line::<f64>(x_text, line_no, "x")?;
            let y = parse_line::<f64>(tokens[1], line_no, "y")?;
            let elevation = parse_line::<f64>(tokens[2], line_no, "elevation")?;
            let height_agl = parse_line::<f64>(tokens[3], line_no, "height_agl")?;
            let weibull_a = parse_line::<f64>(tokens[4], line_no, "weibull_a")?;
            let weibull_k = parse_line::<f64>(tokens[5], line_no, "weibull_k")?;
            let power_density = parse_line::<f64>(tokens[6], line_no, "power_density")?;
            let sector_count = parse_line::<usize>(tokens[7], line_no, "sector_count")?;

            if sector_count == 0 {
                return Err(WrgError::InvalidLine {
                    line: line_no,
                    message: "sector_count must be greater than zero".into(),
                });
            }

            let required = 8 + sector_count * 3;
            if tokens.len() != required {
                return Err(WrgError::InvalidLine {
                    line: line_no,
                    message: format!(
                        "sector_count={sector_count} requires {required} fields, found {}",
                        tokens.len()
                    ),
                });
            }

            let mut sectors = Vec::with_capacity(sector_count);
            for i in 0..sector_count {
                let base = 8 + i * 3;
                // WRG stores sector frequency in permille, A in deci-m/s,
                // and K in centi-units in this file format.
                let frequency_raw =
                    parse_line::<f64>(tokens[base], line_no, "sector_frequency")?;
                let sector_a_raw =
                    parse_line::<f64>(tokens[base + 1], line_no, "sector_weibull_a")?;
                let sector_k_raw =
                    parse_line::<f64>(tokens[base + 2], line_no, "sector_weibull_k")?;

                sectors.push(WindSector {
                    frequency: frequency_raw / 1000.0,
                    weibull_a: sector_a_raw / 10.0,
                    weibull_k: sector_k_raw / 100.0,
                    direction_deg: i as f64 * 360.0 / sector_count as f64,
                });
            }

            let point = GridPoint {
                x,
                y,
                elevation,
                height_agl,
                weibull_a,
                weibull_k,
                power_density,
                sectors,
            };

            let index = points.len();
            let column = index % nx;
            let row = index / nx;
            let expected_x = x_origin + column as f64 * cell_size;
            let expected_y = y_origin + row as f64 * cell_size;

            // The coordinate check catches shifted, shuffled, or malformed grids.
            // A small tolerance accommodates decimal formatting in ASCII WRG files.
            if (x - expected_x).abs() > 0.11 || (y - expected_y).abs() > 0.11 {
                return Err(WrgError::CoordinateMismatch {
                    index,
                    expected_x,
                    expected_y,
                    actual_x: x,
                    actual_y: y,
                });
            }

            points.push(point);
        }

        if points.len() != expected {
            return Err(WrgError::PointCount {
                expected,
                actual: points.len(),
            });
        }

        // Frequencies should sum to 1.0 (within storage rounding tolerance).
        for (index, point) in points.iter().enumerate() {
            let sum: f64 = point.sectors.iter().map(|s| s.frequency).sum();
            if (sum - 1.0).abs() > 0.003 {
                return Err(WrgError::InvalidLine {
                    line: index + 2,
                    message: format!("sector frequencies sum to {sum:.4}, expected 1.0"),
                });
            }
        }

        let _ = header_line_no;
        Ok(Self {
            source_path: None,
            header: WrgHeader {
                nx,
                ny,
                x_origin,
                y_origin,
                cell_size,
            },
            points,
        })
    }

    pub fn point(&self, index: usize) -> Option<&GridPoint> {
        self.points.get(index)
    }

    pub fn point_at(&self, column: usize, row: usize) -> Option<&GridPoint> {
        if column >= self.header.nx || row >= self.header.ny {
            return None;
        }
        self.point(row * self.header.nx + column)
    }

    pub fn height_agl(&self) -> Option<f64> {
        self.points.first().map(|p| p.height_agl)
    }
}

fn parse_header<T: std::str::FromStr>(value: &str, name: &str) -> Result<T, WrgError> {
    value.parse().map_err(|_| {
        WrgError::InvalidHeader(format!("cannot parse {name} from {value:?}"))
    })
}

fn parse_line<T: std::str::FromStr>(
    value: &str,
    line: usize,
    name: &str,
) -> Result<T, WrgError> {
    value.parse().map_err(|_| WrgError::InvalidLine {
        line,
        message: format!("cannot parse {name} from {value:?}"),
    })
}
