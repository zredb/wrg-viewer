mod analysis;
mod render;
mod ui;
mod wrg;

use std::{env, path::PathBuf};

use gpui_kit::{assets::Assets, *};
use wrg::WrgDataset;

fn main() -> anyhow::Result<()> {
    let mut datasets = Vec::new();

    for path in env::args_os().skip(1).map(PathBuf::from) {
        match WrgDataset::from_path(&path) {
            Ok(dataset) => {
                println!(
                    "Loaded {}: {} x {} grid, {} points, {:.0} m AGL",
                    path.display(),
                    dataset.header.nx,
                    dataset.header.ny,
                    dataset.points.len(),
                    dataset.points.first().map(|p| p.height_agl).unwrap_or(0.0),
                );
                datasets.push(dataset);
            }
            Err(error) => {
                eprintln!("Failed to load {}: {error:#}", path.display());
            }
        }
    }

    let initial_status = if datasets.is_empty() {
        "Open a .wrg file to begin. You can also pass one or more WRG paths on the command line."
            .to_string()
    } else {
        format!("Loaded {} WRG file(s).", datasets.len())
    };

    gpui_kit::application()
        .with_assets(Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
                cx.new(|_| ui::ViewerApp::new(datasets, initial_status))
            })
            .expect("failed to open RustWRG Viewer window");
        });

    Ok(())
}
