# RustWRG Viewer

A cross-platform desktop starter application for inspecting ASCII WAsP-style WRG wind-resource grids. The GUI is built with GPUI Kit.

## Implemented in this project

- ASCII WRG parser for the uploaded file layout (`GridPoint` + X coordinate in the first token).
- Header/grid validation: dimensions, point count, row-major coordinates, sector count and frequency sum.
- Mean wind speed from the overall Weibull A/K parameters.
- Sector-weighted Weibull power-density calculation with configurable air density in the analysis API.
- PNG heatmaps for mean wind speed, WRG power density, Weibull A and Weibull K.
- PNG wind-rose and Weibull probability-density plots for the selected grid point.
- GPUI desktop window, file picker, multi-file height switching, map click selection and point details.

## Important format assumptions

This first implementation is based on the uploaded sample:

- Header: `nx ny x_origin y_origin cell_size`.
- Grid rows are stored with X changing fastest, then Y.
- A point line begins with `GridPoint` immediately followed by its X coordinate.
- The point fields are: X, Y, elevation, height AGL, overall Weibull A, overall Weibull K, power density, sector count.
- Each sector is stored as frequency-permille, Weibull-A-in-decimeters-per-second, Weibull-K-in-hundredths.
- Sector centres are assumed evenly spaced clockwise from north, beginning at 0° (N).

The sector encoding and direction convention should be cross-checked against the precise WAsP/exporter version before using the computed sector charts for a formal engineering report. The WRG file does not itself identify a CRS in the inspected sample. Coordinates are therefore displayed as native projected X/Y values; no longitude/latitude is inferred.

The displayed “Mean wind speed” is derived from the overall Weibull A/K parameters:
`mean = A * Gamma(1 + 1/K)`.

The WRG power-density field is displayed as supplied. A separate sector-derived WPD estimate is shown for comparison using air density 1.225 kg/m³:
`WPD = 0.5 * rho * sum(f_i * A_i^3 * Gamma(1 + 3/K_i))`.

## Requirements

- Rust 1.92 or newer.
- GPUI Kit 0.12.0.
- Windows: Windows 10+, Visual Studio 2022 Build Tools/Community with Desktop development with C++, MSVC Rust target, CMake on PATH.
- Linux: Ubuntu 24.04 package set shown below (other distributions need equivalent packages).

### Ubuntu 24.04

```bash
sudo apt update
sudo apt install -y build-essential cmake pkg-config clang \
  libfontconfig-dev libwayland-dev libwebkit2gtk-4.1-dev \
  libxkbcommon-x11-dev libx11-xcb-dev libssl-dev libzstd-dev \
  libvulkan1
```

A working graphical Wayland/X11 session and Vulkan driver are also required.

## Build and run

Open a terminal in this directory:

```bash
rustup update stable
rustup default stable
rustc --version
cargo run --release -- "/path/to/your-file.wrg"
```

Windows PowerShell example:

```powershell
cargo run --release -- "D:\WindData\sample.wrg"
```

Load several WRG files (for example, multiple hub heights) at startup:

```bash
cargo run --release -- "wind_80m.wrg" "wind_100m.wrg" "wind_120m.wrg"
```

The **Open WRG…** button can add more files while the application is running. Previous/Next height switches between loaded files. The application currently assumes one height per WRG file.

## Tests and quality checks

```bash
cargo fmt
cargo test
cargo clippy --all-targets -- -D warnings
```

## Notes

- The GUI stores temporary PNG previews in the operating system temporary directory.
- The heatmap is north-up; mouse selection converts the clicked map position back to the WRG row/column.
- The first version does not perform coordinate reprojection, terrain overlays, interpolation between heights, or turbine-layout overlays.
- The GUI uses a compact native GPUI layout; advanced pan/zoom, a map legend, colour-range controls and CSV/GeoTIFF export are natural next iterations.
