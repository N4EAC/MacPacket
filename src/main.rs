mod startup;
use eframe::egui::{self, Color32, RichText, Vec2};
use egui_plot::{GridMark, Line, Plot, PlotBounds};
use macpacket::{
    audio::{self, Monitor},
    config::{Config, Mode, Ptt},
    hardware::{self, RigModel},
    packet::Packet,
    rig::{self, Rig},
    service::{self, Event, Service, Stats},
};
use std::{
    collections::VecDeque,
    fs,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
const TEAL: Color32 = Color32::from_rgb(82, 220, 189);
const AMBER: Color32 = Color32::from_rgb(246, 190, 96);
const MUTED: Color32 = Color32::from_rgb(139, 157, 179);
const SURFACE: Color32 = Color32::from_rgb(23, 34, 49);
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Overview,
    Packets,
    Audio,
    Station,
    Rig,
    Diagnostics,
}
struct App {
    startup: startup::StartupAnimation,
    config: Config,
    page: Page,
    service: Option<Service>,
    stats: Stats,
    logs: VecDeque<String>,
    packets: VecDeque<Packet>,
    inputs: Vec<String>,
    outputs: Vec<String>,
    serial_ports: Vec<String>,
    rig_models: Vec<RigModel>,
    model_filter: String,
    hardware_tick: Instant,
    inhibit_tx: bool,
    monitor: Option<Monitor>,
    rig: Option<Rig>,
    rig_status: rig::Status,
    rig_process: Option<service::Process>,
    filter: String,
    show_rx: bool,
    show_tx: bool,
    paused: bool,
    frozen: VecDeque<Packet>,
    selected: Option<Packet>,
    notice: String,
    start: Instant,
    chart_tick: Instant,
    last_rx: u64,
    last_tx: u64,
    history: VecDeque<[f64; 3]>,
    traffic_ceiling: f64,
    traffic_active: bool,
    spectrum: Vec<[f64; 2]>,
    wave: Vec<[f64; 2]>,
    rms: Option<f64>,
    peak: Option<f64>,
    clips: u64,
    audio_rate: u32,
    audio_error: String,
    tune_hz: String,
    rig_mode: String,
    rig_bw: u32,
}
impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        ctx.set_visuals(egui::Visuals::dark());
        let mut style = (*ctx.style()).clone();
        let mut fonts = egui::FontDefinitions::default();
        fonts.families.insert(
            egui::FontFamily::Proportional,
            fonts.families[&egui::FontFamily::Monospace].clone(),
        );
        ctx.set_fonts(fonts);
        style.spacing.item_spacing = Vec2::new(6.0, 5.0);
        style.spacing.button_padding = Vec2::new(8.0, 3.0);
        style.spacing.interact_size = Vec2::new(36.0, 21.0);
        style.spacing.text_edit_width = 190.0;
        style.spacing.combo_width = 200.0;
        style.spacing.indent = 12.0;
        for font in style.text_styles.values_mut() {
            font.family = egui::FontFamily::Monospace;
            font.size = 12.0;
        }
        style
            .text_styles
            .insert(egui::TextStyle::Small, egui::FontId::monospace(10.0));
        style.visuals.panel_fill = Color32::from_rgb(15, 24, 37);
        style.visuals.window_fill = SURFACE;
        style.visuals.extreme_bg_color = Color32::from_rgb(11, 19, 30);
        style.visuals.widgets.inactive.bg_fill = SURFACE;
        style.visuals.widgets.inactive.bg_stroke =
            egui::Stroke::new(1.0_f32, Color32::from_rgb(65, 85, 105));
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(35, 61, 72);
        style.visuals.selection.bg_fill = Color32::from_rgb(28, 91, 83);
        style.visuals.override_text_color = Some(Color32::from_rgb(220, 229, 239));
        style
            .text_styles
            .insert(egui::TextStyle::Heading, egui::FontId::monospace(16.0));
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::monospace(12.0));
        ctx.set_style(style);
        let (config, notice) = match Config::load() {
            Ok(c) => (c, String::new()),
            Err(e) => (
                Config::default(),
                format!("Profile could not be loaded: {e}"),
            ),
        };
        Self {
            startup: startup::StartupAnimation::default(),
            config,
            page: Page::Overview,
            service: None,
            stats: Stats::default(),
            logs: VecDeque::new(),
            packets: VecDeque::new(),
            inputs: audio::inputs(),
            outputs: audio::outputs(),
            serial_ports: hardware::serial_ports(),
            rig_models: hardware::rig_models(),
            model_filter: String::new(),
            hardware_tick: Instant::now(),
            inhibit_tx: false,
            monitor: None,
            rig: None,
            rig_status: rig::Status::default(),
            rig_process: None,
            filter: String::new(),
            show_rx: true,
            show_tx: true,
            paused: false,
            frozen: VecDeque::new(),
            selected: None,
            notice,
            start: Instant::now(),
            chart_tick: Instant::now(),
            last_rx: 0,
            last_tx: 0,
            history: VecDeque::new(),
            traffic_ceiling: 1000.0,
            traffic_active: false,
            spectrum: vec![],
            wave: vec![],
            rms: None,
            peak: None,
            clips: 0,
            audio_rate: 0,
            audio_error: String::new(),
            tune_hz: "145050000".into(),
            rig_mode: "FM".into(),
            rig_bw: 0,
        }
    }
    fn log(&mut self, s: impl Into<String>) {
        if self.logs.len() >= 2000 {
            self.logs.pop_front();
        }
        self.logs.push_back(format!(
            "{}  {}",
            chrono::Local::now().format("%H:%M:%S"),
            s.into()
        ));
    }
    fn poll(&mut self) {
        if self.hardware_tick.elapsed() >= Duration::from_secs(2) {
            self.serial_ports = hardware::serial_ports();
            self.hardware_tick = Instant::now();
        }
        let events: Vec<_> = self
            .service
            .as_ref()
            .map(|s| s.events.try_iter().take(1024).collect())
            .unwrap_or_default();
        let mut finished = None;
        for event in events {
            match event {
                Event::Log(s) => self.log(s),
                Event::Packet(p) => {
                    if self.packets.len() >= 5000 {
                        self.packets.pop_front();
                    }
                    self.packets.push_back(p);
                }
                Event::Stats(s) => self.stats = s,
                Event::Finished(s) => finished = Some(s),
            }
        }
        if let Some(s) = finished {
            self.service = None;
            self.stats.connected = false;
            self.stats.clients = 0;
            self.notice = s.clone();
            self.log(s);
        }
        if let Some(service) = self.service.as_ref() {
            self.inhibit_tx = !service.armed.load(Ordering::SeqCst);
        }
        if let Some(rig) = self.rig.as_ref() {
            for status in rig.updates.try_iter() {
                self.rig_status = status;
            }
        }
        if let Some(process) = self.rig_process.as_mut() {
            if let Some(status) = process.exited() {
                self.notice = format!("Managed rigctld exited: {status}");
                self.rig_process = None;
            }
        }
        if self.chart_tick.elapsed() >= Duration::from_millis(250) {
            let dt = self.chart_tick.elapsed().as_secs_f64();
            let rx = self.stats.rx_bytes.saturating_sub(self.last_rx) as f64 * 8.0 / dt;
            let tx = self.stats.tx_bytes.saturating_sub(self.last_tx) as f64 * 8.0 / dt;
            // Fit the first real burst, then expand only for a new peak.
            // Idle samples and history expiry never rescale the plot.
            let peak = rx.max(tx);
            if peak.is_finite()
                && peak > 0.0
                && (!self.traffic_active || peak > self.traffic_ceiling)
            {
                let target = (peak * 1.2).max(1.0);
                let magnitude = 10.0_f64.powf(target.log10().floor());
                let step = [1.0, 2.0, 5.0, 10.0]
                    .into_iter()
                    .find(|step| step * magnitude >= target)
                    .unwrap_or(10.0);
                self.traffic_ceiling = step * magnitude;
                self.traffic_active = true;
            }
            self.last_rx = self.stats.rx_bytes;
            self.last_tx = self.stats.tx_bytes;
            if self.history.len() >= 240 {
                self.history.pop_front();
            }
            let now = self.start.elapsed().as_secs_f64();
            self.history.push_back([now, rx, tx]);
            while self.history.front().is_some_and(|p| p[0] < now - 60.0) {
                self.history.pop_front();
            }
            self.rms = None;
            self.peak = None;
            self.audio_error.clear();
            if let Some(m) = self.monitor.as_ref() {
                if let Ok(s) = m.samples.try_lock() {
                    if s.last.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
                        self.rms = Some(audio::db(s.rms));
                        self.peak = Some(audio::db(s.peak));
                        self.spectrum = audio::spectrum(&s.ring, s.rate);
                        self.wave = s
                            .ring
                            .iter()
                            .rev()
                            .take(512)
                            .enumerate()
                            .map(|(i, x)| [i as f64 / s.rate as f64 * 1000.0, *x as f64])
                            .collect();
                    }
                    self.clips = s.clips;
                    self.audio_rate = s.rate;
                    self.audio_error = s.error.clone().unwrap_or_default();
                }
            } else {
                self.spectrum.clear();
                self.wave.clear();
            }
            self.chart_tick = Instant::now();
        }
    }
    fn stop(&mut self) {
        self.service = None;
        self.stats.connected = false;
        self.stats.clients = 0;
        self.log("Station stopped; TX disabled");
    }
    fn export(&mut self, logs: bool) {
        let dir = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
            .join("Downloads");
        let path = dir.join(format!(
            "macpacket-{}-{}.{}",
            if logs { "log" } else { "capture" },
            chrono::Local::now().format("%Y%m%d-%H%M%S-%3f"),
            if logs { "txt" } else { "json" }
        ));
        let result = (|| -> Result<(), String> {
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let text = if logs {
                self.logs.iter().cloned().collect::<Vec<_>>().join("\n")
            } else {
                serde_json::to_string_pretty(&self.packets).map_err(|e| e.to_string())?
            };
            fs::write(&path, text).map_err(|e| e.to_string())
        })();
        self.notice = match result {
            Ok(()) => format!("Saved {}", path.display()),
            Err(e) => format!("Export failed: {e}"),
        };
    }
    fn overview(&mut self, ui: &mut egui::Ui) {
        heading(
            ui,
            "Station overview",
            "Packet radio · audio intelligence · MacWinlink connectivity",
        );
        if !self.config.external {
            ui.horizontal(|ui| {
                ui.label("RF modem profile");
                ui.add_enabled_ui(self.service.is_none(), |ui| {
                    egui::ComboBox::from_id_salt("overview-rf-mode")
                        .selected_text(self.config.mode.label())
                        .width(240.0)
                        .show_ui(ui, |ui| {
                            for mode in Mode::ALL {
                                ui.selectable_value(&mut self.config.mode, mode, mode.label());
                            }
                        });
                });
                if self.service.is_some() {
                    ui.label(
                        RichText::new("Stop to change the RF profile, then Start again.")
                            .small()
                            .color(MUTED),
                    );
                }
            });

            if matches!(
                self.config.mode,
                Mode::G3ruh9600 | Mode::G3ruh19200 | Mode::G3ruh38400 | Mode::CustomG3ruh
            ) {
                ui.label(
                    RichText::new("G3RUH: flat radio data path required.")
                        .small()
                        .color(AMBER),
                );
            }
            ui.add_space(8.0);
        }
        ui.columns(4, |cols| {
            metric(
                &mut cols[0],
                "RECEIVED",
                &self.stats.rx.to_string(),
                &format!("{} bytes from backend", self.stats.rx_bytes),
                TEAL,
            );
            metric(
                &mut cols[1],
                "TX ACCEPTED",
                &self.stats.tx.to_string(),
                "Submitted to backend; RF unconfirmed",
                AMBER,
            );
            metric(
                &mut cols[2],
                "KISS CLIENTS",
                &format!("{} / 8", self.stats.clients),
                "Local applications connected",
                TEAL,
            );
            metric(
                &mut cols[3],
                "INPUT RMS",
                &self
                    .rms
                    .map(|n| format!("{n:.1} dBFS"))
                    .unwrap_or("—".into()),
                if self.monitor.is_some() {
                    "Live audio monitor"
                } else {
                    "Audio monitor is off"
                },
                TEAL,
            );
        });
        ui.add_space(8.0);
        ui.columns(2, |cols| {
            card(&mut cols[0], |ui| {
                ui.strong("Packet throughput");
                // Use a fixed relative time axis. Auto-fitting absolute timestamps
                // continually moves grid lines, even when every sample is zero.
                let now = self.history.back().map_or(0.0, |p| p[0]);
                let idle = self.history.iter().all(|p| p[1] == 0.0 && p[2] == 0.0);
                let points = |channel: usize| -> Vec<[f64; 2]> {
                    if idle {
                        vec![[-60.0, 0.0], [0.0, 0.0]]
                    } else {
                        self.history
                            .iter()
                            .map(|p| [p[0] - now, p[channel]])
                            .collect()
                    }
                };
                let rx = points(1);
                let tx = points(2);
                let latest = self.history.back().copied().unwrap_or([0.0; 3]);
                let peak = self
                    .history
                    .iter()
                    .fold(0.0_f64, |peak, p| peak.max(p[1]).max(p[2]));
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(TEAL, format!("RX {}", format_bps(latest[1])));
                    ui.colored_label(AMBER, format!("TX {}", format_bps(latest[2])));
                    ui.label(
                        RichText::new(format!("60 s peak {}", format_bps(peak)))
                            .small()
                            .color(MUTED),
                    );
                });
                let ceiling = self.traffic_ceiling;
                ui.add_space(5.0);
                let traffic_plot = Plot::new("traffic")
                    .height(155.0)
                    .show_axes([false, true])
                    .y_axis_min_width(85.0)
                    .y_grid_spacer(move |_| {
                        (0..=4)
                            .map(|i| GridMark {
                                value: ceiling * i as f64 / 4.0,
                                step_size: ceiling / 4.0,
                            })
                            .collect()
                    })
                    .y_axis_formatter(|mark, _| format!("{}  ", format_bps(mark.value)))
                    .x_grid_spacer(|_| {
                        [-60.0, -45.0, -30.0, -15.0, 0.0]
                            .into_iter()
                            .map(|value| GridMark {
                                value,
                                step_size: 15.0,
                            })
                            .collect()
                    })
                    .x_axis_formatter(|mark, _| {
                        if mark.value.abs() < 0.01 {
                            "Now".into()
                        } else {
                            format!("{:.0} s ago", -mark.value)
                        }
                    })
                    .label_formatter(|name, point| {
                        format!("{name}\n{}\n{:.1} s ago", format_bps(point.y), -point.x)
                    })
                    .auto_bounds(false)
                    .allow_drag(false)
                    .allow_zoom(false)
                    .allow_scroll(false)
                    .show(ui, |plot| {
                        plot.set_plot_bounds(PlotBounds::from_min_max(
                            [-60.0, 0.0],
                            [0.0, self.traffic_ceiling],
                        ));
                        plot.line(Line::new(rx).color(TEAL).name("RX bps"));
                        plot.line(Line::new(tx).color(AMBER).name("TX submitted bps"));
                    });
                // Keep the time labels in their own row: egui_plot centers
                // endpoint labels on the frame, colliding at the bottom-left.
                ui.add_space(8.0);
                let (time_row, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 20.0),
                    egui::Sense::hover(),
                );
                let ticks: &[f64] = if traffic_plot.transform.frame().width() >= 320.0 {
                    &[-60.0, -45.0, -30.0, -15.0, 0.0]
                } else {
                    &[-60.0, -30.0, 0.0]
                };
                for &tick in ticks {
                    let align = if tick == -60.0 {
                        egui::Align2::LEFT_CENTER
                    } else if tick == 0.0 {
                        egui::Align2::RIGHT_CENTER
                    } else {
                        egui::Align2::CENTER_CENTER
                    };
                    let text = if tick == 0.0 {
                        "Now".into()
                    } else {
                        format!("{:.0} s ago", -tick)
                    };
                    ui.painter().text(
                        egui::pos2(
                            traffic_plot.transform.position_from_point_x(tick),
                            time_row.center().y,
                        ),
                        align,
                        text,
                        egui::FontId::monospace(10.0),
                        MUTED,
                    );
                }
            });
            card(&mut cols[1], |ui| {
                ui.strong("Receive spectrum");
                ui.label(
                    RichText::new("1024-point Hann FFT · selected monitor input")
                        .small()
                        .color(MUTED),
                );
                self.spectrum_plot(ui, 150.0);
            });
        });
        ui.add_space(8.0);
        ui.columns(2,|cols|{
            card(&mut cols[0],|ui|{
                ui.strong("Connection path");ui.add_space(6.0);
                row(ui,"MacWinlink",&format!("KISS TCP · 127.0.0.1:{}",self.config.kiss_port));
                row(ui,"Modem",if self.stats.connected{"Connected"}else{"Offline"});
                row(ui,"RF profile",if self.config.external{"External TNC owns modulation"}else{self.config.mode.label()});
                row(ui,"Rig",&self.rig_status.frequency.map(|hz|format!("{:.6} MHz · {}",hz as f64/1e6,self.rig_status.mode)).unwrap_or("Hamlib not connected".into()));
                ui.add_space(8.0);if ui.button("Copy KISS address").clicked(){ui.ctx().copy_text(format!("127.0.0.1:{}",self.config.kiss_port));}
            });
            card(&mut cols[1],|ui|{
                ui.strong("Transport health");ui.add_space(6.0);row(ui,"TX rejected",&self.stats.rejected.to_string());row(ui,"Malformed frames",&self.stats.malformed.to_string());row(ui,"Slow clients disconnected",&self.stats.slow_clients.to_string());row(ui,"UI events dropped",&self.stats.event_drops.to_string());
                ui.label(RichText::new("FCS is checked by the modem. KISS does not carry FCS, SNR, DCD, or RF power telemetry.").small().color(MUTED));
            });
        });
        ui.add_space(8.0);
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong("Recent activity");
                if ui.small_button("Open diagnostics").clicked() {
                    self.page = Page::Diagnostics;
                }
            });
            for line in self.logs.iter().rev().take(5) {
                ui.label(RichText::new(line).monospace().size(12.0).color(MUTED));
            }
            if self.logs.is_empty() {
                ui.label(
                    RichText::new(
                        "Start the station to connect the modem and accept KISS clients.",
                    )
                    .color(MUTED),
                );
            }
        });
    }
    fn spectrum_plot(&self, ui: &mut egui::Ui, height: f32) {
        if self.rms.is_none() {
            ui.label(RichText::new("No live audio samples").color(MUTED));
        }
        Plot::new(format!("spectrum-{}", height))
            .height(height)
            .include_y(-100.0)
            .include_y(0.0)
            .include_x(0.0)
            .include_x(12000.0)
            .allow_scroll(false)
            .show(ui, |plot| {
                plot.line(
                    Line::new(self.spectrum.clone())
                        .color(TEAL)
                        .name("dBFS / Hz"),
                )
            });
    }
    fn packets(&mut self, ui: &mut egui::Ui) {
        heading(
            ui,
            "Packet monitor",
            "Decoded AX.25 addresses, control frames, payload and raw bytes",
        );
        ui.horizontal(|ui| {
            ui.label("Filter");
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("Callsign, path, type or payload")
                    .desired_width(280.0),
            );
            ui.checkbox(&mut self.show_rx, "RX");
            ui.checkbox(&mut self.show_tx, "TX");
            if ui.checkbox(&mut self.paused, "Freeze view").changed() && self.paused {
                self.frozen = self.packets.clone();
            }
            if ui.button("Export capture").clicked() {
                self.export(false);
            }
            if ui.button("Clear").clicked() {
                self.packets.clear();
                self.selected = None;
            }
        });
        ui.label(RichText::new(format!("{} retained / 5000 maximum · TX means submitted, not transmitted · numbered-frame bytes depend on AX.25 modulo",self.packets.len())).small().color(MUTED));
        {
            let query = self.filter.to_lowercase();
            egui::ScrollArea::both()
                .id_salt("packets")
                .max_height((ui.available_height() - 210.0).max(160.0))
                .show(ui, |ui| {
                    egui::Grid::new("packet-grid")
                        .num_columns(7)
                        .striped(true)
                        .min_col_width(65.0)
                        .show(ui, |ui| {
                            for h in [
                                "TIME",
                                "DIR",
                                "SOURCE",
                                "DESTINATION",
                                "TYPE",
                                "VIA",
                                "PAYLOAD / CONTROL BYTES",
                            ] {
                                ui.label(RichText::new(h).small().color(MUTED));
                            }
                            ui.end_row();
                            for p in (if self.paused {
                                &self.frozen
                            } else {
                                &self.packets
                            })
                            .iter()
                            .rev()
                            .filter(|p| {
                                (self.show_rx && p.direction == "RX"
                                    || self.show_tx && p.direction == "TX")
                                    && (query.is_empty()
                                        || format!(
                                            "{} {} {} {} {}",
                                            p.source, p.destination, p.path, p.kind, p.info
                                        )
                                        .to_lowercase()
                                        .contains(&query))
                            })
                            .take(1000)
                            {
                                if ui
                                    .selectable_label(false, RichText::new(&p.time).monospace())
                                    .clicked()
                                {
                                    self.selected = Some(p.clone());
                                }
                                ui.colored_label(
                                    if p.direction == "RX" { TEAL } else { AMBER },
                                    &p.direction,
                                );
                                ui.label(&p.source);
                                ui.label(&p.destination);
                                ui.label(&p.kind);
                                ui.label(&p.path);
                                ui.label(
                                    RichText::new(p.info.chars().take(100).collect::<String>())
                                        .monospace(),
                                );
                                ui.end_row();
                            }
                        });
                });
        }
        if self.paused {
            ui.label("View frozen; capture continues.");
        }
        ui.separator();
        if let Some(p) = self.selected.as_ref() {
            ui.horizontal(|ui| {
                ui.strong(format!(
                    "{} → {} · {} · {} bytes",
                    p.source,
                    p.destination,
                    p.kind,
                    p.bytes.len()
                ));
                if ui.button("Copy hex").clicked() {
                    ui.ctx().copy_text(p.hex());
                }
            });
            ui.label(&p.info);
            egui::ScrollArea::vertical()
                .max_height(125.0)
                .show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(p.hex()).monospace()).wrap());
                });
        } else {
            ui.label(
                RichText::new("Select a packet timestamp to inspect its payload and hex bytes.")
                    .color(MUTED),
            );
        }
    }
    fn audio(&mut self, ui: &mut egui::Ui) {
        heading(
            ui,
            "Audio lab",
            "Live input level, clipping, waveform and spectrum",
        );
        ui.horizontal(|ui| {
            device_combo(
                ui,
                "Monitor input",
                &mut self.config.monitor_input,
                &self.inputs,
            );
            if self.monitor.is_none() {
                if ui.button("Start audio monitor").clicked() {
                    match Monitor::start(&self.config.monitor_input) {
                        Ok(m) => {
                            self.monitor = Some(m);
                            self.log("Audio monitor started");
                        }
                        Err(e) => self.notice = e,
                    }
                }
            } else if ui.button("Stop monitor").clicked() {
                self.monitor = None;
                self.rms = None;
                self.peak = None;
            }
            if ui.button("Refresh devices").clicked() {
                self.inputs = audio::inputs();
                self.outputs = audio::outputs();
                self.serial_ports = hardware::serial_ports();
            }
        });

        ui.columns(4, |cols| {
            metric(
                &mut cols[0],
                "RMS",
                &self
                    .rms
                    .map(|v| format!("{v:.1} dBFS"))
                    .unwrap_or("—".into()),
                "Digital full scale",
                TEAL,
            );
            metric(
                &mut cols[1],
                "PEAK",
                &self
                    .peak
                    .map(|v| format!("{v:.1} dBFS"))
                    .unwrap_or("—".into()),
                "Latest callback peak",
                AMBER,
            );
            metric(
                &mut cols[2],
                "CLIPPED SAMPLES",
                &self.clips.to_string(),
                "Absolute amplitude ≥ 0.999",
                AMBER,
            );
            metric(
                &mut cols[3],
                "CAPTURE RATE",
                &if self.audio_rate == 0 {
                    "—".into()
                } else {
                    format!("{} Hz", self.audio_rate)
                },
                "Monitor device native rate",
                TEAL,
            );
        });
        ui.add_space(8.0);
        card(ui, |ui| {
            ui.strong("Spectrum · Hz / dBFS");
            self.spectrum_plot(ui, 175.0);
        });
        ui.add_space(8.0);
        card(ui, |ui| {
            ui.strong("Waveform · latest samples · ms / amplitude");
            Plot::new("waveform")
                .height(120.0)
                .include_y(-1.0)
                .include_y(1.0)
                .allow_scroll(false)
                .show(ui, |plot| {
                    plot.line(Line::new(self.wave.clone()).color(TEAL))
                });
        });
        if !self.audio_error.is_empty() {
            ui.colored_label(AMBER, &self.audio_error);
        }
    }
    fn station(&mut self, ui: &mut egui::Ui) {
        heading(
            ui,
            "Station setup",
            "Saved profiles · sound-card modem · DigiRig and external TNCs",
        );
        let running = self.service.is_some();
        if running {
            ui.colored_label(AMBER, "Stop the station to change its configuration.");
        }
        ui.add_enabled_ui(!running,|ui|{
            card(ui,|ui|{
                ui.horizontal(|ui|{ui.strong("Modem engine");ui.checkbox(&mut self.config.external,"Use an external KISS TNC");});
                egui::Grid::new("station").num_columns(2).spacing([12.0,6.0]).show(ui,|ui|{
                    ui.label("Station callsign");ui.text_edit_singleline(&mut self.config.callsign);ui.end_row();
                    ui.label("MacWinlink KISS port");ui.add(egui::DragValue::new(&mut self.config.kiss_port).range(1024..=65535));ui.end_row();
                    ui.label("Backend KISS port");ui.add(egui::DragValue::new(&mut self.config.backend_port).range(1024..=65535));ui.end_row();
                    if !self.config.external {

                        ui.label("RF modem profile");egui::ComboBox::from_id_salt("mode").selected_text(self.config.mode.label()).width(240.0).show_ui(ui,|ui|{for mode in Mode::ALL{ui.selectable_value(&mut self.config.mode,mode,mode.label());}});ui.end_row();
                        if matches!(self.config.mode,Mode::CustomAfsk|Mode::CustomG3ruh){ui.label("Custom bit rate");ui.add(egui::DragValue::new(&mut self.config.custom_bps).range(100..=40000));ui.end_row();}
                        if self.config.mode==Mode::CustomAfsk{ui.label("Mark / space (Hz)");ui.horizontal(|ui|{ui.add(egui::DragValue::new(&mut self.config.mark).range(300..=5000));ui.add(egui::DragValue::new(&mut self.config.space).range(300..=5000));});ui.end_row();}
                        ui.label("Modem sample rate");egui::ComboBox::from_id_salt("rate").selected_text(format!("{} Hz",self.config.sample_rate)).show_ui(ui,|ui|{for r in [44100,48000,96000,192000]{ui.selectable_value(&mut self.config.sample_rate,r,format!("{r} Hz"));}});ui.end_row();
                        ui.label("Receive audio");device_combo(ui,"rxdev",&mut self.config.input,&self.inputs);ui.end_row();
                        ui.label("Transmit audio");device_combo(ui,"txdev",&mut self.config.output,&self.outputs);ui.end_row();
                    }
                });
                if self.config.external{ui.colored_label(AMBER,"External TNC must provide KISS on 127.0.0.1 at the backend port. It owns RF rate, audio and PTT. TX disarm cannot control its other clients.");}
                else{ui.label(RichText::new("9600+: flat radio data path required. 19200/38400 experimental.").color(MUTED));}
            });
            if !self.config.external{
                ui.add_space(8.0);card(ui,|ui|{
                    ui.strong("PTT & channel access");
                    ui.horizontal(|ui|{for (p,label) in [(Ptt::Vox,"VOX / audio PTT"),(Ptt::Rts,"Serial RTS"),(Ptt::Dtr,"Serial DTR"),(Ptt::Hamlib,"Hamlib rigctld")]{ui.selectable_value(&mut self.config.ptt,p,label);}});
                    if matches!(self.config.ptt,Ptt::Rts|Ptt::Dtr){ui.horizontal(|ui|{ui.label("PTT device");serial_combo(ui,"ptt-port",&mut self.config.serial,&self.serial_ports);ui.checkbox(&mut self.config.invert_ptt,"Invert");});}
                    if self.config.ptt==Ptt::Hamlib{ui.label(format!("Backend uses Hamlib model 2 at 127.0.0.1:{}. Connect your rig in Rig control first.",self.config.rig_port));}
                    ui.horizontal_wrapped(|ui|{ui.label("TX delay ms");ui.add(egui::DragValue::new(&mut self.config.tx_delay).speed(10).range(0..=2550));ui.label("TX tail ms");ui.add(egui::DragValue::new(&mut self.config.tx_tail).speed(10).range(0..=2550));ui.label("Persistence");ui.add(egui::DragValue::new(&mut self.config.persist));ui.label("Slot ms");ui.add(egui::DragValue::new(&mut self.config.slot).speed(10).range(10..=2550));});
                });
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Save profile").clicked() {
                self.notice = match self.config.validate().and_then(|_| self.config.save()) {
                    Ok(()) => "Profile saved.".into(),
                    Err(e) => e,
                };
            }
            if ui
                .add_enabled(
                    !running,
                    egui::Button::new("Refresh audio & serial devices"),
                )
                .clicked()
            {
                self.inputs = audio::inputs();
                self.outputs = audio::outputs();
                self.serial_ports = hardware::serial_ports();
            }
        });
    }

    fn rig(&mut self, ui: &mut egui::Ui) {
        heading(
            ui,
            "Rig control",
            "Hamlib rigctld · frequency, mode and PTT readback",
        );
        card(ui, |ui| {
            ui.horizontal(|ui| {
                pill(
                    ui,
                    if self.rig_status.connected {
                        "CONNECTED"
                    } else {
                        "OFFLINE"
                    },
                    if self.rig_status.connected {
                        TEAL
                    } else {
                        MUTED
                    },
                );
                ui.label(format!("127.0.0.1:{}", self.config.rig_port));
                if self.rig.is_none() {
                    if ui.button("Connect").clicked() {
                        self.rig = Some(Rig::start(self.config.rig_port));
                    }
                } else if ui.button("Disconnect").clicked() {
                    self.rig = None;
                    self.rig_status = rig::Status::default();
                }
            });
            ui.add_space(10.0);
            ui.label(
                RichText::new(
                    self.rig_status
                        .frequency
                        .map(|hz| format!("{:.6} MHz", hz as f64 / 1e6))
                        .unwrap_or("— MHz".into()),
                )
                .size(24.0)
                .monospace()
                .color(TEAL),
            );
            ui.label(format!(
                "{}   bandwidth {} Hz   PTT: {}",
                self.rig_status.mode,
                self.rig_status.bandwidth,
                match self.rig_status.ptt {
                    Some(true) => "KEYED",
                    Some(false) => "idle",
                    None => "unavailable",
                }
            ));
            if !self.rig_status.error.is_empty() {
                ui.colored_label(AMBER, &self.rig_status.error);
            }
            ui.add_enabled_ui(self.rig_status.connected, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Frequency Hz");
                    ui.text_edit_singleline(&mut self.tune_hz);
                    if ui.button("Set frequency").clicked() {
                        match self.tune_hz.parse::<u64>() {
                            Ok(hz) if hz > 0 => {
                                if let Some(r) = &self.rig {
                                    if r.commands.try_send(rig::Command::Tune(hz)).is_err() {
                                        self.notice = "Hamlib command queue full".into();
                                    }
                                }
                            }
                            _ => self.notice = "Enter a frequency in integer Hz".into(),
                        }
                    }
                });
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("rig-mode")
                        .selected_text(&self.rig_mode)
                        .show_ui(ui, |ui| {
                            for mode in ["FM", "PKTFM", "USB", "LSB", "PKTUSB", "PKTLSB", "AM"] {
                                ui.selectable_value(&mut self.rig_mode, mode.to_string(), mode);
                            }
                        });
                    ui.label("Bandwidth Hz (0 = default)");
                    ui.add(egui::DragValue::new(&mut self.rig_bw).range(0..=200000));
                    if ui.button("Set mode").clicked() {
                        if let Some(r) = &self.rig {
                            let _ = r
                                .commands
                                .try_send(rig::Command::Mode(self.rig_mode.clone(), self.rig_bw));
                        }
                    }
                    if ui.button("Unkey PTT").clicked() {
                        if let Some(r) = &self.rig {
                            let _ = r.commands.try_send(rig::Command::Unkey);
                        }
                    }
                });
            });
        });
        ui.add_space(8.0);
        card(ui, |ui| {
            ui.strong("Hamlib radio");
            ui.add_enabled_ui(
                self.rig_process.is_none() && self.service.is_none() && self.rig.is_none(),
                |ui| {
                    egui::Grid::new("hamlib-config")
                        .num_columns(2)
                        .spacing([12.0, 6.0])
                        .show(ui, |ui| {
                            ui.label("Radio model");
                            let selected = self
                                .rig_models
                                .iter()
                                .find(|m| m.id == self.config.rig_model)
                                .map(|m| format!("{} [{}]", m.name, m.id))
                                .unwrap_or_else(|| {
                                    format!("Model {} unavailable", self.config.rig_model)
                                });
                            egui::ComboBox::from_id_salt("hamlib-model")
                                .width(310.0)
                                .selected_text(selected)
                                .wrap_mode(egui::TextWrapMode::Truncate)
                                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                                .show_ui(ui, |ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.model_filter)
                                            .hint_text("Search manufacturer or model...")
                                            .desired_width(300.0),
                                    );
                                    let filter = self.model_filter.to_lowercase();
                                    egui::ScrollArea::vertical()
                                        .max_height(230.0)
                                        .show(ui, |ui| {
                                            for model in self.rig_models.iter().filter(|m| {
                                                filter.is_empty()
                                                    || m.name.to_lowercase().contains(&filter)
                                                    || m.id.to_string().contains(&filter)
                                            }) {
                                                if ui
                                                    .selectable_value(
                                                        &mut self.config.rig_model,
                                                        model.id,
                                                        format!("{} [{}]", model.name, model.id),
                                                    )
                                                    .on_hover_text(&model.status)
                                                    .clicked()
                                                {
                                                    ui.memory_mut(|memory| memory.close_popup());
                                                }
                                            }
                                        });
                                });
                            ui.end_row();
                            ui.label("Radio serial device");
                            serial_combo(
                                ui,
                                "cat-port",
                                &mut self.config.rig_serial,
                                &self.serial_ports,
                            );
                            ui.end_row();
                            ui.label("CAT baud");
                            egui::ComboBox::from_id_salt("cat-baud")
                                .selected_text(self.config.rig_baud.to_string())
                                .width(110.0)
                                .show_ui(ui, |ui| {
                                    for baud in [
                                        300, 600, 1200, 2400, 4800, 9600, 19200, 38400, 57600,
                                        115200, 230400,
                                    ] {
                                        ui.selectable_value(
                                            &mut self.config.rig_baud,
                                            baud,
                                            baud.to_string(),
                                        );
                                    }
                                });
                            ui.end_row();
                            ui.label("Hamlib TCP port");
                            ui.add(
                                egui::DragValue::new(&mut self.config.rig_port).range(1024..=65535),
                            );
                            ui.end_row();
                        });
                },
            );
            ui.horizontal(|ui| {
                if self.rig_process.is_none() {
                    if ui.button("Start radio control").clicked() {
                        match service::start_rigctld(&self.config) {
                            Ok(p) => {
                                self.rig_process = Some(p);
                                self.rig = Some(Rig::start(self.config.rig_port));
                                self.log("Bundled Hamlib started");
                            }
                            Err(e) => self.notice = e,
                        }
                    }
                } else if ui
                    .add_enabled(
                        self.service.is_none(),
                        egui::Button::new("Stop radio control"),
                    )
                    .clicked()
                {
                    self.rig = None;
                    self.rig_process = None;
                    self.rig_status = rig::Status::default();
                }
                if ui.small_button("Refresh ports").clicked() {
                    self.serial_ports = hardware::serial_ports();
                }
            });
        });
    }
    fn diagnostics(&mut self, ui: &mut egui::Ui) {
        heading(
            ui,
            "Diagnostics",
            "Backend output, connection events and generated configuration",
        );
        ui.horizontal(|ui| {
            if ui.button("Export log").clicked() {
                self.export(true);
            }
            if ui.button("Clear log").clicked() {
                self.logs.clear();
            }
            ui.label(format!("{} / 2000 lines retained", self.logs.len()));
        });
        egui::CollapsingHeader::new("Generated Dire Wolf configuration").show(ui, |ui| match self
            .config
            .direwolf_config()
        {
            Ok(c) => {
                ui.monospace(&c);
                if ui.button("Copy config").clicked() {
                    ui.ctx().copy_text(c);
                }
            }
            Err(e) => {
                ui.colored_label(AMBER, e);
            }
        });

        egui::ScrollArea::both()
            .id_salt("logs")
            .stick_to_bottom(true)
            .show(ui, |ui| {
                for line in &self.logs {
                    ui.label(RichText::new(line).monospace().size(12.0));
                }
            });
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if self.startup.show(ctx) {
            return;
        }
        self.poll();
        ctx.request_repaint_after(Duration::from_millis(100));
        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Label::new(RichText::new("Mac Packet").size(16.0).strong())
                            .sense(egui::Sense::click()),
                    )
                    .on_hover_text("Replay startup animation while stopped")
                    .clicked()
                    && self.service.is_none()
                {
                    self.startup.replay();
                    ctx.request_repaint();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Stop").color(Color32::WHITE))
                                .fill(Color32::from_rgb(136, 53, 54)),
                        )
                        .clicked()
                    {
                        self.stop();
                        if let Some(r) = &self.rig {
                            let _ = r.commands.try_send(rig::Command::Unkey);
                        }
                    }
                    if ui.checkbox(&mut self.inhibit_tx, "Inhibit TX").changed() {
                        if let Some(service) = &self.service {
                            service.armed.store(!self.inhibit_tx, Ordering::SeqCst);
                        }
                        self.log(if self.inhibit_tx {
                            "TX inhibited"
                        } else {
                            "TX enabled"
                        });
                    }
                    if ui
                        .add_enabled(
                            self.service.is_none(),
                            egui::Button::new(RichText::new("Start").color(TEAL)),
                        )
                        .clicked()
                    {
                        match Service::start_with_inhibit(self.config.clone(), self.inhibit_tx) {
                            Ok(service) => {
                                self.service = Some(service);
                                self.stats = Stats::default();
                                self.last_rx = 0;
                                self.last_tx = 0;
                                self.history.clear();
                                self.traffic_ceiling = 1000.0;
                                self.traffic_active = false;
                                self.notice.clear();
                                self.log("Modem starting");
                            }
                            Err(e) => self.notice = e,
                        }
                    }
                    pill(
                        ui,
                        if self.stats.connected {
                            "ONLINE"
                        } else if self.service.is_some() {
                            "STARTING"
                        } else {
                            "OFFLINE"
                        },
                        if self.stats.connected { TEAL } else { MUTED },
                    );
                });
            });
        });
        egui::TopBottomPanel::top("navigation").show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (page, label) in [
                    (Page::Overview, "Overview"),
                    (Page::Packets, "Packets"),
                    (Page::Audio, "Audio"),
                    (Page::Station, "Modem"),
                    (Page::Rig, "Radio"),
                    (Page::Diagnostics, "Log"),
                ] {
                    ui.selectable_value(&mut self.page, page, label);
                }
            });
        });
        egui::TopBottomPanel::bottom("footer").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{}   ·   {}   ·   KISS 127.0.0.1:{}",
                        self.config.callsign.to_uppercase(),
                        if self.config.external {
                            "External TNC"
                        } else {
                            self.config.mode.label()
                        },
                        self.config.kiss_port
                    ))
                    .small()
                    .color(MUTED),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "SESSION {:02}:{:02}:{:02}",
                            self.stats.uptime as u64 / 3600,
                            self.stats.uptime as u64 / 60 % 60,
                            self.stats.uptime as u64 % 60
                        ))
                        .small()
                        .monospace()
                        .color(MUTED),
                    );
                });
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(6.0);
            if !self.notice.is_empty() {
                egui::Frame::new()
                    .fill(Color32::from_rgb(62, 48, 30))
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(AMBER, &self.notice);
                            if ui.small_button("Dismiss").clicked() {
                                self.notice.clear();
                            }
                        });
                    });
                ui.add_space(8.0);
            }
            match self.page {
                Page::Overview => {
                    egui::ScrollArea::vertical()
                        .show(ui, |ui| self.overview(ui))
                        .inner
                }
                Page::Packets => self.packets(ui),
                Page::Audio => {
                    egui::ScrollArea::vertical()
                        .show(ui, |ui| self.audio(ui))
                        .inner
                }
                Page::Station => {
                    egui::ScrollArea::vertical()
                        .show(ui, |ui| self.station(ui))
                        .inner
                }
                Page::Rig => {
                    egui::ScrollArea::vertical()
                        .show(ui, |ui| self.rig(ui))
                        .inner
                }
                Page::Diagnostics => self.diagnostics(ui),
            }
        });
    }
}
fn format_bps(value: f64) -> String {
    if value >= 1_000_000.0 {
        format!("{:.2} Mbit/s", value / 1_000_000.0)
    } else if value >= 1000.0 {
        format!("{:.2} kbit/s", value / 1000.0)
    } else if value > 0.0 && value < 10.0 {
        format!("{value:.1} bit/s")
    } else {
        format!("{value:.0} bit/s")
    }
}
fn heading(ui: &mut egui::Ui, title: &str, _subtitle: &str) {
    ui.heading(title);
    ui.add_space(8.0);
}
fn card(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(SURFACE)
        .corner_radius(6.0)
        .inner_margin(9.0)
        .show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 2.0).max(0.0));
            body(ui);
        });
}
fn metric(ui: &mut egui::Ui, label: &str, value: &str, caption: &str, color: Color32) {
    card(ui, |ui| {
        ui.label(RichText::new(label).small().color(MUTED));
        ui.add_space(4.0);
        ui.label(RichText::new(value).size(19.0).color(color))
            .on_hover_text(caption);
    });
}
fn row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(label).color(MUTED));
        ui.label(value);
    });
}
fn pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.12))
        .corner_radius(5.0)
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().strong().color(color));
        });
}
fn serial_combo(ui: &mut egui::Ui, id: &str, selected: &mut String, ports: &[String]) {
    let label = if selected.is_empty() {
        "Select device".into()
    } else if ports.contains(selected) {
        selected.clone()
    } else {
        format!("{} (unavailable)", selected)
    };
    egui::ComboBox::from_id_salt(id)
        .width(270.0)
        .selected_text(label)
        .wrap_mode(egui::TextWrapMode::Truncate)
        .show_ui(ui, |ui| {
            ui.selectable_value(selected, String::new(), "None");
            for port in ports {
                ui.selectable_value(selected, port.clone(), port);
            }
            if ports.is_empty() {
                ui.label(RichText::new("No serial devices found").color(MUTED));
            }
        });
}
fn device_combo(ui: &mut egui::Ui, id: &str, selected: &mut String, devices: &[String]) {
    egui::ComboBox::from_id_salt(id)
        .width(230.0)
        .selected_text(if selected.is_empty() {
            "System default"
        } else {
            selected.as_str()
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(selected, String::new(), "System default");
            for name in devices {
                ui.selectable_value(selected, name.clone(), name);
            }
        });
}
fn main() -> eframe::Result {
    if std::env::args().any(|a| a == "--print-config") {
        match Config::load().and_then(|mut c| {
            audio::resolve_modem_devices(&mut c)?;
            c.direwolf_config()
        }) {
            Ok(s) => print!("{s}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/mac-packet-icon.png"))
                    .expect("bundled Mac Packet icon must be a valid PNG"),
            )
            .with_inner_size([980.0, 700.0])
            .with_min_inner_size([820.0, 580.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Mac Packet",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
