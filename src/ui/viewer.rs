use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use gpui_kit::{
    component::button::{Button, ButtonVariants},
    *,
};

use crate::{
    analysis::{mean_wind_speed, sector_weighted_power_density},
    render::{
        HeatmapMetric, render_heatmap, render_weibull_chart, render_wind_rose,
    },
    wrg::{GridPoint, WrgDataset},
};

use gpui_base::ElementExt;


pub struct ViewerApp {
    datasets: Vec<WrgDataset>,
    active_dataset: usize,
    selected_index: usize,
    metric: HeatmapMetric,
    map_path: PathBuf,
    rose_path: PathBuf,
    weibull_path: PathBuf,
    map_bounds: Option<Bounds<Pixels>>,
    status: String,
}

impl ViewerApp {
    pub fn new(datasets: Vec<WrgDataset>, status: String) -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or_default();
        let temp = std::env::temp_dir();
        let mut app = Self {
            datasets,
            active_dataset: 0,
            selected_index: 0,
            metric: HeatmapMetric::MeanWindSpeed,
            map_path: temp.join(format!("rust_wrg_map_{nonce}.png")),
            rose_path: temp.join(format!("rust_wrg_rose_{nonce}.png")),
            weibull_path: temp.join(format!("rust_wrg_weibull_{nonce}.png")),
            map_bounds: None,
            status,
        };
        app.refresh_all();
        app
    }

    fn dataset(&self) -> Option<&WrgDataset> {
        self.datasets.get(self.active_dataset)
    }

    fn selected_point(&self) -> Option<&GridPoint> {
        self.dataset()?.point(self.selected_index)
    }

    fn refresh_all(&mut self) {
        let Some(dataset) = self.dataset() else {
            return;
        };
        match render_heatmap(dataset, self.metric, &self.map_path) {
            Ok(()) => self.status = format!(
                "{} — {} × {} grid",
                dataset.source_path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "WRG".into()),
                dataset.header.nx,
                dataset.header.ny
            ),
            Err(error) => self.status = format!("Map rendering failed: {error:#}"),
        }
        self.refresh_point_charts();
    }

    fn refresh_map(&mut self) {
        if let Some(dataset) = self.dataset() {
            if let Err(error) = render_heatmap(dataset, self.metric, &self.map_path) {
                self.status = format!("Map rendering failed: {error:#}");
            }
        }
    }

    fn refresh_point_charts(&mut self) {
        let render_results = self.selected_point().map(|point| {
            let rose_result = render_wind_rose(point, &self.rose_path);
            let weibull_result = render_weibull_chart(point, &self.weibull_path);

            (rose_result, weibull_result)
        });

        // 此时对 self 的不可变借用已经结束，可以修改 status。
        if let Some((rose_result, weibull_result)) = render_results {
            if let Err(error) = rose_result {
                self.status = format!("Wind rose rendering failed: {error:#}");
            }

            if let Err(error) = weibull_result {
                self.status = format!("Weibull rendering failed: {error:#}");
            }
        }
    }

    fn open_wrg(&mut self, cx: &mut Context<Self>) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("WAsP WRG", &["wrg"])
            .pick_file()
        else {
            return;
        };

        match WrgDataset::from_path(&path) {
            Ok(dataset) => {
                self.datasets.push(dataset);
                self.active_dataset = self.datasets.len() - 1;
                self.selected_index = 0;
                self.refresh_all();
            }
            Err(error) => {
                self.status = format!("Cannot open {}: {error}", path.display());
            }
        }
        cx.notify();
    }

    fn change_metric(&mut self, metric: HeatmapMetric, cx: &mut Context<Self>) {
        self.metric = metric;
        self.refresh_map();
        cx.notify();
    }

    fn previous_height(&mut self, cx: &mut Context<Self>) {
        if !self.datasets.is_empty() {
            self.active_dataset = self.active_dataset.saturating_sub(1);
            self.selected_index = 0;
            self.refresh_all();
            cx.notify();
        }
    }

    fn next_height(&mut self, cx: &mut Context<Self>) {
        if !self.datasets.is_empty() {
            self.active_dataset = (self.active_dataset + 1).min(self.datasets.len() - 1);
            self.selected_index = 0;
            self.refresh_all();
            cx.notify();
        }
    }

    fn on_map_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.button != MouseButton::Left {
            return;
        }
        let Some(bounds) = self.map_bounds else {
            return;
        };
        let Some(dataset) = self.dataset() else {
            return;
        };

        let width = f32::from(bounds.size.width).max(1.0);
        let height = f32::from(bounds.size.height).max(1.0);
        let local_x = f32::from(event.position.x - bounds.origin.x);
        let local_y = f32::from(event.position.y - bounds.origin.y);

        let col = ((local_x / width).clamp(0.0, 0.999_999) * dataset.header.nx as f32)
            .floor() as usize;
        let screen_row =
            ((local_y / height).clamp(0.0, 0.999_999) * dataset.header.ny as f32).floor()
                as usize;

        // The map image is north-up, while WRG rows start at the lowest Y.
        let data_row = dataset.header.ny - 1 - screen_row;
        self.selected_index = data_row * dataset.header.nx + col;
        self.refresh_point_charts();
        cx.notify();
    }
}

impl Render for ViewerApp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let map_path = self.map_path.clone();
        let map_owner = cx.entity().clone();
        let has_data = !self.datasets.is_empty();

        let mut root = div()
            .flex()
            .flex_col()
            .size_full()
            .gap_3()
            .p_4()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        Button::new("open-wrg")
                            .label("Open WRG…")
                            .primary()
                            .on_click(cx.listener(|this, _, _, cx| this.open_wrg(cx))),
                    )
                    .child(
                        Button::new("previous-height")
                            .label("Previous height")
                            .on_click(cx.listener(|this, _, _, cx| this.previous_height(cx))),
                    )
                    .child(
                        Button::new("next-height")
                            .label("Next height")
                            .on_click(cx.listener(|this, _, _, cx| this.next_height(cx))),
                    )
                    .child(format!(
                        "Loaded heights/files: {}",
                        self.datasets.len()
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        Button::new("metric-speed")
                            .label("Mean wind speed")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.change_metric(HeatmapMetric::MeanWindSpeed, cx)
                            })),
                    )
                    .child(
                        Button::new("metric-wpd")
                            .label("Power density")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.change_metric(HeatmapMetric::PowerDensity, cx)
                            })),
                    )
                    .child(
                        Button::new("metric-a")
                            .label("Weibull A")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.change_metric(HeatmapMetric::WeibullA, cx)
                            })),
                    )
                    .child(
                        Button::new("metric-k")
                            .label("Weibull K")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.change_metric(HeatmapMetric::WeibullK, cx)
                            })),
                    ),
            )
            .child(format!("Status: {}", self.status));

        if !has_data {
            return root.child(
                div()
                    .p_6()
                    .child("No WRG loaded.")
                    .child("Click “Open WRG…” or start the program with one or more .wrg file paths.")
                    .into_any_element(),
            );
        }

        let dataset = self.dataset().expect("dataset checked above");
        let point = self.selected_point().expect("selected point is in range");
        let mean_speed = mean_wind_speed(point);
        let computed_wpd = sector_weighted_power_density(point, 1.225);
        let height = dataset.height_agl().unwrap_or(0.0);
        let selected_index = self.selected_index;
        let col = selected_index % dataset.header.nx;
        let row = selected_index / dataset.header.nx;

        let rose_path = self.rose_path.clone();
        let weibull_path = self.weibull_path.clone();

        root = root.child(
            div()
                .flex()
                .flex_row()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(format!(
                            "{} — {} ({} × {})",
                            dataset.source_path.as_ref().map(|p| p.file_name().unwrap_or_default().to_string_lossy().to_string()).unwrap_or_else(|| "WRG".into()),
                            self.metric.label(),
                            dataset.header.nx,
                            dataset.header.ny
                        ))
                        .child(
                            div()
                                .w(px(560.0))
                                .h(px(656.0))
                                .relative()
                                .on_mouse_down(MouseButton::Left, cx.listener(Self::on_map_mouse_down))
                                .on_prepaint(move |bounds, _, cx| {
                                    map_owner.update(cx, |this, _| {
                                        this.map_bounds = Some(bounds);
                                    });
                                })
                                .child(
                                    img(map_path)
                                        .w_full()
                                        .h_full()
                                        .object_fit(ObjectFit::Fill),
                                ),
                        )
                        .child(format!(
                            "Click the map to inspect a grid point. Map metric: {} ({})",
                            self.metric.label(),
                            self.metric.unit()
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .w(px(500.0))
                        .child("Selected grid point")
                        .child(format!("Grid index: ({col}, {row})"))
                        .child(format!("X: {:.1} m", point.x))
                        .child(format!("Y: {:.1} m", point.y))
                        .child(format!("Elevation: {:.1} m", point.elevation))
                        .child(format!("Height AGL: {:.1} m", point.height_agl))
                        .child(format!("Weibull A: {:.3} m/s", point.weibull_a))
                        .child(format!("Weibull K: {:.3}", point.weibull_k))
                        .child(format!("Mean wind speed: {:.3} m/s", mean_speed))
                        .child(format!("WRG power density: {:.1} W/m²", point.power_density))
                        .child(format!("Sector-derived WPD (rho=1.225): {:.1} W/m²", computed_wpd))
                        .child(format!("Selected height: {:.1} m AGL", height))
                        .child("Wind rose (sector frequency)")
                        .child(
                            img(rose_path)
                                .w(px(300.0))
                                .h(px(300.0))
                                .object_fit(ObjectFit::Contain),
                        )
                        .child("Weibull probability density")
                        .child(
                            img(weibull_path)
                                .w(px(420.0))
                                .h(px(245.0))
                                .object_fit(ObjectFit::Contain),
                        )
                        .child("Sector data: direction / frequency / A / K")
                        .children(point.sectors.iter().map(|s| {
                            format!(
                                "{:>5.1}°  {:>5.1}%  A={:.1}  K={:.2}",
                                s.direction_deg,
                                s.frequency * 100.0,
                                s.weibull_a,
                                s.weibull_k
                            )
                        })),
                ),
        );

        root
    }
}
