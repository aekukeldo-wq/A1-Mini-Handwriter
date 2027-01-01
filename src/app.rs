use crate::config::{load_state, save_state, GridType, PaperPreset, SavedState};
use crate::gcode::{
    build_calibration_box, build_gcode, filter_strokes, generate_strokes, validate_bed, BedStroke,
    ViewMode,
};
use crate::glyphs::GlyphStore;
use egui::{
    Color32, ColorImage, FontId, Frame, Margin, Pos2, Rect, RichText, Rounding, Sense, Stroke,
    TextureHandle, TextureOptions, Ui, Vec2,
};

const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

#[derive(Clone, Copy, PartialEq, Eq)]
enum SidebarTab {
    Text,
    Paper,
    Font,
    Printer,
    Glyphs,
}

#[derive(Clone, Copy)]
struct Palette {
    bg: Color32,
    panel: Color32,
    card: Color32,
    card_border: Color32,
    surface: Color32,
    text: Color32,
    muted: Color32,
    accent: Color32,
    accent_hover: Color32,
    accent_soft: Color32,
    cyan: Color32,
    warn: Color32,
    err: Color32,
    err_soft: Color32,
    bed_fill: Color32,
    bed_border: Color32,
}

impl Palette {
    fn for_theme(dark: bool) -> Self {
        if dark {
            Self {
                bg: Color32::from_rgb(10, 14, 23),           // #0a0e17
                panel: Color32::from_rgb(15, 22, 35),        // #0f1623
                card: Color32::from_rgb(20, 29, 46),         // #141d2e
                card_border: Color32::from_rgb(38, 50, 72),  // #263248
                surface: Color32::from_rgb(27, 38, 58),      // #1b263a
                text: Color32::from_rgb(241, 245, 249),      // #f1f5f9
                muted: Color32::from_rgb(148, 163, 184),     // #94a3b8
                accent: Color32::from_rgb(16, 185, 129),     // #10b981
                accent_hover: Color32::from_rgb(5, 150, 105),
                accent_soft: Color32::from_rgba_unmultiplied(16, 185, 129, 34),
                cyan: Color32::from_rgb(14, 165, 233),       // #0ea5e9
                warn: Color32::from_rgb(245, 158, 11),       // #f59e0b
                err: Color32::from_rgb(248, 113, 113),       // #f87171
                err_soft: Color32::from_rgba_unmultiplied(239, 68, 68, 36),
                bed_fill: Color32::from_rgb(24, 34, 52),
                bed_border: Color32::from_rgb(71, 85, 105),
            }
        } else {
            Self {
                bg: Color32::from_rgb(241, 245, 249),        // #f1f5f9
                panel: Color32::from_rgb(255, 255, 255),     // #ffffff
                card: Color32::from_rgb(248, 250, 252),      // #f8fafc
                card_border: Color32::from_rgb(226, 232, 240),
                surface: Color32::from_rgb(226, 232, 240),
                text: Color32::from_rgb(15, 23, 42),         // #0f172a
                muted: Color32::from_rgb(100, 116, 139),     // #64748b
                accent: Color32::from_rgb(5, 150, 105),      // #059669
                accent_hover: Color32::from_rgb(4, 120, 87),
                accent_soft: Color32::from_rgba_unmultiplied(16, 185, 129, 28),
                cyan: Color32::from_rgb(2, 132, 199),
                warn: Color32::from_rgb(217, 119, 6),
                err: Color32::from_rgb(220, 38, 38),
                err_soft: Color32::from_rgba_unmultiplied(239, 68, 68, 24),
                bed_fill: Color32::from_rgb(226, 232, 240),
                bed_border: Color32::from_rgb(148, 163, 184),
            }
        }
    }
}

pub struct HandwriterApp {
    state: SavedState,
    glyphs: GlyphStore,
    tab: SidebarTab,
    view_mode: ViewMode,
    cached_strokes: Vec<BedStroke>,
    dirty: bool,
    save_timer: f64,
    toast: Option<(String, f64)>,
    icon_tex: Option<TextureHandle>,

    // Preview pan/zoom
    zoom: f32,
    pan: Vec2,

    // Glyph editor state
    selected_char: char,
    selected_variant: usize,
    active_stroke: Vec<[f32; 2]>,
    is_drawing_glyph: bool,
}

impl HandwriterApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let state = load_state();
        let glyphs = GlyphStore::load();
        apply_studio_theme(&cc.egui_ctx, state.dark_theme);
        let icon_tex = load_icon_texture(&cc.egui_ctx);
        let cached_strokes = generate_strokes(&state.text, &state.cfg, &glyphs);
        Self {
            state,
            glyphs,
            tab: SidebarTab::Text,
            view_mode: ViewMode::All,
            cached_strokes,
            dirty: false,
            save_timer: 0.0,
            toast: None,
            icon_tex,
            zoom: 1.0,
            pan: Vec2::ZERO,
            selected_char: 'А',
            selected_variant: 0,
            active_stroke: Vec::new(),
            is_drawing_glyph: false,
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>, now: f64) {
        self.toast = Some((msg.into(), now + 3.2));
    }

    fn mark_dirty(&mut self, now: f64) {
        self.dirty = true;
        self.save_timer = now + 0.35;
    }

    fn save_gcode_dialog(&mut self, part: Option<u8>, now: f64) {
        let (title, default_name, filtered): (&str, &str, Vec<&BedStroke>) = match part {
            Some(1) => (
                "Part 1 (Top)",
                "homework_part1.gcode",
                filter_strokes(&self.cached_strokes, ViewMode::Part1),
            ),
            Some(2) => (
                "Part 2 (Bottom + Rail Shift)",
                "homework_part2.gcode",
                filter_strokes(&self.cached_strokes, ViewMode::Part2),
            ),
            _ => (
                "Full Sheet",
                "homework_full.gcode",
                filter_strokes(&self.cached_strokes, ViewMode::All),
            ),
        };
        if filtered.is_empty() {
            self.show_toast("Нет штрихов для сохранения в этой части", now);
            return;
        }
        let gcode = build_gcode(&filtered, &self.state.cfg, title);
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("G-code", &["gcode"])
            .set_file_name(default_name)
            .save_file()
        {
            match std::fs::write(&path, gcode) {
                Ok(_) => self.show_toast(
                    format!(
                        "Сохранено: {}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    now,
                ),
                Err(e) => self.show_toast(format!("Ошибка записи: {}", e), now),
            }
        }
    }

    fn save_calibration_dialog(&mut self, now: f64) {
        let gcode = build_calibration_box(&self.state.cfg);
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("G-code", &["gcode"])
            .set_file_name("calibration_box_20mm.gcode")
            .save_file()
        {
            match std::fs::write(&path, gcode) {
                Ok(_) => self.show_toast("Сохранён calibration_box_20mm.gcode", now),
                Err(e) => self.show_toast(format!("Ошибка записи: {}", e), now),
            }
        }
    }
}

fn load_icon_texture(ctx: &egui::Context) -> Option<TextureHandle> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_img = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture("studio_app_icon", color_img, TextureOptions::LINEAR))
}

fn apply_studio_theme(ctx: &egui::Context, dark: bool) {
    let p = Palette::for_theme(dark);
    let mut style = (*ctx.style()).clone();
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    v.panel_fill = p.panel;
    v.window_fill = p.card;
    v.extreme_bg_color = p.bg;
    v.faint_bg_color = p.surface;
    v.window_rounding = Rounding::same(12.0);
    v.menu_rounding = Rounding::same(10.0);

    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

    v.widgets.noninteractive.bg_fill = p.card;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.card_border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.noninteractive.rounding = Rounding::same(8.0);

    v.widgets.inactive.bg_fill = p.surface;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.card_border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.inactive.rounding = Rounding::same(8.0);

    v.widgets.hovered.bg_fill = p.card_border;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.hovered.rounding = Rounding::same(8.0);

    v.widgets.active.bg_fill = p.accent_hover;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.widgets.active.rounding = Rounding::same(8.0);

    style.visuals = v;
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(11.0, 6.0);
    style.spacing.window_margin = Margin::same(12.0);
    style.spacing.slider_width = 175.0;
    ctx.set_style(style);
}

fn studio_card(ui: &mut Ui, p: Palette, title: Option<&str>, add_contents: impl FnOnce(&mut Ui)) {
    Frame::none()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.card_border))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::same(12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if let Some(t) = title {
                ui.label(RichText::new(t).strong().size(13.0).color(p.text));
                ui.add_space(4.0);
            }
            add_contents(ui);
        });
    ui.add_space(4.0);
}

fn pill_tab(ui: &mut Ui, p: Palette, selected: bool, label: &str) -> bool {
    let fill = if selected { p.accent_soft } else { Color32::TRANSPARENT };
    let border = if selected {
        Stroke::new(1.0_f32, p.accent)
    } else {
        Stroke::new(1.0_f32, Color32::TRANSPARENT)
    };
    let text_col = if selected { p.accent } else { p.muted };
    let btn = egui::Button::new(RichText::new(label).size(12.5).strong().color(text_col))
        .fill(fill)
        .stroke(border)
        .rounding(Rounding::same(8.0));
    ui.add(btn).clicked()
}

fn draw_dashed_rect(painter: &egui::Painter, rect: Rect, stroke: Stroke, dash: f32, gap: f32) {
    let edges = [
        (rect.left_top(), rect.right_top()),
        (rect.right_top(), rect.right_bottom()),
        (rect.right_bottom(), rect.left_bottom()),
        (rect.left_bottom(), rect.left_top()),
    ];
    for (a, b) in edges {
        let dir = b - a;
        let len = dir.length();
        if len <= 0.001 {
            continue;
        }
        let step = dir / len;
        let mut t = 0.0;
        while t < len {
            let t_end = (t + dash).min(len);
            painter.line_segment([a + step * t, a + step * t_end], stroke);
            t += dash + gap;
        }
    }
}

impl eframe::App for HandwriterApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);
        let p = Palette::for_theme(self.state.dark_theme);

        if self.dirty {
            self.cached_strokes =
                generate_strokes(&self.state.text, &self.state.cfg, &self.glyphs);
            self.dirty = false;
        }
        if self.save_timer > 0.0 && now >= self.save_timer {
            save_state(&self.state);
            self.save_timer = 0.0;
        }

        let validation = validate_bed(&self.cached_strokes, &self.state.cfg, self.view_mode);

        // Sleek Studio Header Bar
        egui::TopBottomPanel::top("top_bar")
            .frame(
                Frame::none()
                    .fill(p.panel)
                    .stroke(Stroke::new(1.0_f32, p.card_border))
                    .inner_margin(Margin::symmetric(16.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.icon_tex {
                        ui.add(
                            egui::Image::new(tex)
                                .fit_to_exact_size(Vec2::splat(34.0))
                                .rounding(Rounding::same(9.0)),
                        );
                        ui.add_space(4.0);
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("A1 Mini Handwriter")
                                    .size(16.0)
                                    .strong()
                                    .color(p.text),
                            );
                            Frame::none()
                                .fill(p.accent_soft)
                                .rounding(Rounding::same(6.0))
                                .inner_margin(Margin::symmetric(6.0, 2.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("v4.0 · Rust")
                                            .size(11.0)
                                            .strong()
                                            .color(p.accent),
                                    );
                                });
                        });
                        ui.label(
                            RichText::new("Bambu Lab A1 mini · 180×180 мм")
                                .size(11.5)
                                .color(p.muted),
                        );
                    });

                    ui.add_space(16.0);

                    // Validation status pill
                    let (st_bg, st_fg) = if validation.ok {
                        (p.accent_soft, p.accent)
                    } else {
                        (p.err_soft, p.err)
                    };
                    Frame::none()
                        .fill(st_bg)
                        .stroke(Stroke::new(1.0_f32, st_fg))
                        .rounding(Rounding::same(20.0))
                        .inner_margin(Margin::symmetric(12.0, 5.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(&validation.message)
                                    .size(12.0)
                                    .strong()
                                    .color(st_fg),
                            );
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let theme_btn = if self.state.dark_theme {
                            "Светлая тема"
                        } else {
                            "Тёмная тема"
                        };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(theme_btn).size(12.0).color(p.text))
                                    .fill(p.card)
                                    .rounding(Rounding::same(8.0)),
                            )
                            .clicked()
                        {
                            self.state.dark_theme = !self.state.dark_theme;
                            apply_studio_theme(ctx, self.state.dark_theme);
                            self.mark_dirty(now);
                        }

                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("P2 G-code").size(12.0).color(p.text),
                                )
                                .fill(p.card)
                                .rounding(Rounding::same(8.0)),
                            )
                            .clicked()
                        {
                            self.save_gcode_dialog(Some(2), now);
                        }

                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("P1 G-code").size(12.0).color(p.text),
                                )
                                .fill(p.card)
                                .rounding(Rounding::same(8.0)),
                            )
                            .clicked()
                        {
                            self.save_gcode_dialog(Some(1), now);
                        }

                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Скачать G-code")
                                        .size(12.5)
                                        .color(Color32::WHITE)
                                        .strong(),
                                )
                                .fill(p.accent)
                                .stroke(Stroke::NONE)
                                .rounding(Rounding::same(8.0)),
                            )
                            .clicked()
                        {
                            self.save_gcode_dialog(None, now);
                        }
                    });
                });
            });

        // Bottom toast bar
        if let Some((msg, expire)) = &self.toast {
            if now < *expire {
                egui::TopBottomPanel::bottom("toast_bar")
                    .frame(
                        Frame::none()
                            .fill(p.card)
                            .stroke(Stroke::new(1.0_f32, p.accent))
                            .inner_margin(Margin::symmetric(16.0, 7.0)),
                    )
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(msg).strong().color(p.accent));
                        });
                    });
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            } else {
                self.toast = None;
            }
        }

        // Left Studio Sidebar
        egui::SidePanel::left("sidebar")
            .resizable(true)
            .default_width(390.0)
            .min_width(330.0)
            .frame(
                Frame::none()
                    .fill(p.panel)
                    .stroke(Stroke::new(1.0_f32, p.card_border))
                    .inner_margin(Margin::same(12.0)),
            )
            .show(ctx, |ui| {
                // Pill tabs
                Frame::none()
                    .fill(p.bg)
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::same(4.0))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if pill_tab(ui, p, self.tab == SidebarTab::Text, "Текст") {
                                self.tab = SidebarTab::Text;
                            }
                            if pill_tab(ui, p, self.tab == SidebarTab::Paper, "Лист") {
                                self.tab = SidebarTab::Paper;
                            }
                            if pill_tab(ui, p, self.tab == SidebarTab::Font, "Почерк") {
                                self.tab = SidebarTab::Font;
                            }
                            if pill_tab(ui, p, self.tab == SidebarTab::Printer, "Принтер") {
                                self.tab = SidebarTab::Printer;
                            }
                            if pill_tab(ui, p, self.tab == SidebarTab::Glyphs, "Буквы") {
                                self.tab = SidebarTab::Glyphs;
                            }
                        });
                    });
                ui.add_space(10.0);

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.tab {
                        SidebarTab::Text => self.ui_tab_text(ui, p, now),
                        SidebarTab::Paper => self.ui_tab_paper(ui, p, now),
                        SidebarTab::Font => self.ui_tab_font(ui, p, now),
                        SidebarTab::Printer => self.ui_tab_printer(ui, p, now),
                        SidebarTab::Glyphs => self.ui_tab_glyphs(ui, p, now),
                    });
            });

        // Central Preview Canvas
        egui::CentralPanel::default()
            .frame(Frame::none().fill(p.bg).inner_margin(Margin::same(14.0)))
            .show(ctx, |ui| {
                // Floating toolbar card above bed preview
                Frame::none()
                    .fill(p.panel)
                    .stroke(Stroke::new(1.0_f32, p.card_border))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::symmetric(12.0, 7.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if pill_tab(ui, p, self.view_mode == ViewMode::All, "Весь лист") {
                                self.view_mode = ViewMode::All;
                            }
                            if pill_tab(ui, p, self.view_mode == ViewMode::Part1, "Часть 1 (верх)")
                            {
                                self.view_mode = ViewMode::Part1;
                            }
                            if pill_tab(
                                ui,
                                p,
                                self.view_mode == ViewMode::Part2,
                                "Часть 2 (низ + сдвиг)",
                            ) {
                                self.view_mode = ViewMode::Part2;
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("Сброс вида").clicked() {
                                        self.zoom = 1.0;
                                        self.pan = Vec2::ZERO;
                                    }
                                    ui.label(
                                        RichText::new(format!(
                                            "Зум: {:.0}%  ·  Штрихов: {}",
                                            self.zoom * 100.0,
                                            validation.stroke_count
                                        ))
                                        .size(12.0)
                                        .color(p.muted),
                                    );
                                },
                            );
                        });
                    });
                ui.add_space(10.0);

                // Interactive preview surface
                let avail = Vec2::new(ui.available_width(), (ui.available_height() - 34.0).max(120.0));
                let (rect, response) = ui.allocate_exact_size(avail, Sense::click_and_drag());
                let painter = ui.painter_at(rect);

                painter.rect_filled(rect, 12.0, p.panel);
                painter.rect_stroke(rect, 12.0, Stroke::new(1.0_f32, p.card_border));

                if response.dragged() {
                    self.pan += response.drag_delta();
                }
                if response.hovered() {
                    let scroll = ui.input(|i| i.raw_scroll_delta.y);
                    if scroll.abs() > 0.01 {
                        let factor = if scroll > 0.0 { 1.12 } else { 1.0 / 1.12 };
                        self.zoom = (self.zoom * factor).clamp(0.4, 5.0);
                    }
                }

                let cfg = &self.state.cfg;
                let base_scale = ((rect.width() - 72.0) / cfg.bed_w)
                    .min((rect.height() - 72.0) / cfg.bed_h)
                    .max(0.5);
                let scale = base_scale * self.zoom;
                let center = rect.center() + self.pan;

                let bed_to_screen = |bx: f32, by: f32| -> Pos2 {
                    Pos2::new(
                        center.x + (bx - cfg.bed_w * 0.5) * scale,
                        center.y - (by - cfg.bed_h * 0.5) * scale,
                    )
                };

                // Bed shadow & fill
                let bed_tl = bed_to_screen(0.0, cfg.bed_h);
                let bed_br = bed_to_screen(cfg.bed_w, 0.0);
                let bed_rect = Rect::from_two_pos(bed_tl, bed_br);
                painter.rect_filled(
                    bed_rect.translate(Vec2::new(0.0, 4.0)),
                    8.0,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 45),
                );
                painter.rect_filled(bed_rect, 8.0, p.bed_fill);
                painter.rect_stroke(bed_rect, 8.0, Stroke::new(1.6_f32, p.bed_border));

                // Paper sheet with subtle shadow
                let p_tl = bed_to_screen(cfg.paper_origin_x, cfg.paper_origin_y + cfg.paper_h);
                let p_br = bed_to_screen(cfg.paper_origin_x + cfg.paper_w, cfg.paper_origin_y);
                let paper_rect = Rect::from_two_pos(p_tl, p_br);
                painter.rect_filled(
                    paper_rect.translate(Vec2::new(2.0, 3.0)),
                    2.0,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 35),
                );
                painter.rect_filled(paper_rect, 2.0, Color32::from_rgb(252, 252, 249));
                painter.rect_stroke(
                    paper_rect,
                    2.0,
                    Stroke::new(1.2_f32, Color32::from_rgb(148, 163, 184)),
                );

                // Notebook grid
                let grid_col = Color32::from_rgb(198, 212, 232);
                let step = cfg.grid_step_mm.max(2.0);
                match cfg.grid_type {
                    GridType::Cell => {
                        let mut x = step;
                        while x < cfg.paper_w {
                            painter.line_segment(
                                [
                                    bed_to_screen(cfg.paper_origin_x + x, cfg.paper_origin_y),
                                    bed_to_screen(
                                        cfg.paper_origin_x + x,
                                        cfg.paper_origin_y + cfg.paper_h,
                                    ),
                                ],
                                Stroke::new(0.6_f32, grid_col),
                            );
                            x += step;
                        }
                        let mut y = step;
                        while y < cfg.paper_h {
                            painter.line_segment(
                                [
                                    bed_to_screen(cfg.paper_origin_x, cfg.paper_origin_y + y),
                                    bed_to_screen(
                                        cfg.paper_origin_x + cfg.paper_w,
                                        cfg.paper_origin_y + y,
                                    ),
                                ],
                                Stroke::new(0.6_f32, grid_col),
                            );
                            y += step;
                        }
                    }
                    GridType::Lined => {
                        let mut y = step;
                        while y < cfg.paper_h {
                            painter.line_segment(
                                [
                                    bed_to_screen(cfg.paper_origin_x, cfg.paper_origin_y + y),
                                    bed_to_screen(
                                        cfg.paper_origin_x + cfg.paper_w,
                                        cfg.paper_origin_y + y,
                                    ),
                                ],
                                Stroke::new(0.75_f32, grid_col),
                            );
                            y += step;
                        }
                    }
                    GridType::Blank => {}
                }

                // Pen-reach zone (orange dashed)
                let reach_tl = bed_to_screen(cfg.pen_offset_x, cfg.bed_h + cfg.pen_offset_y);
                let reach_br = bed_to_screen(cfg.bed_w + cfg.pen_offset_x, cfg.pen_offset_y);
                draw_dashed_rect(
                    &painter,
                    Rect::from_two_pos(reach_tl, reach_br),
                    Stroke::new(1.5_f32, p.warn),
                    7.0,
                    5.0,
                );

                // Split line
                if cfg.split_enabled {
                    let sy = cfg.bed_h - cfg.split_y_mm;
                    painter.line_segment(
                        [bed_to_screen(0.0, sy), bed_to_screen(cfg.bed_w, sy)],
                        Stroke::new(1.3_f32, p.cyan),
                    );
                }

                // Handwriting strokes
                let ink_p1 = Color32::from_rgb(29, 78, 216);
                let ink_p2 = Color32::from_rgb(13, 148, 136);
                for s in filter_strokes(&self.cached_strokes, self.view_mode) {
                    let col = if s.part == 1 { ink_p1 } else { ink_p2 };
                    let st = Stroke::new((1.15 * self.zoom.sqrt()).max(0.85), col);
                    for win in s.points.windows(2) {
                        painter.line_segment(
                            [
                                bed_to_screen(win[0][0], win[0][1]),
                                bed_to_screen(win[1][0], win[1][1]),
                            ],
                            st,
                        );
                    }
                }

                // Clean axis labels
                painter.text(
                    bed_to_screen(3.0, 3.0),
                    egui::Align2::LEFT_BOTTOM,
                    "(0, 0)",
                    FontId::proportional(11.0),
                    p.muted,
                );
                painter.text(
                    bed_to_screen(cfg.bed_w - 3.0, cfg.bed_h - 3.0),
                    egui::Align2::RIGHT_TOP,
                    format!("Стол {:.0}×{:.0} мм", cfg.bed_w, cfg.bed_h),
                    FontId::proportional(11.0),
                    p.muted,
                );

                // Legend row under canvas
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.colored_label(Color32::from_rgb(29, 78, 216), "● Часть 1 (верх)");
                    ui.colored_label(Color32::from_rgb(13, 148, 136), "● Часть 2 (сдвиг)");
                    ui.colored_label(p.warn, "╌ Зона пера (pen offset)");
                    ui.colored_label(p.cyan, "— Линия деления");
                });
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        save_state(&self.state);
    }
}

impl HandwriterApp {
    fn ui_tab_text(&mut self, ui: &mut Ui, p: Palette, now: f64) {
        studio_card(ui, p, Some("Текст домашки"), |ui| {
            let resp = ui.add(
                egui::TextEdit::multiline(&mut self.state.text)
                    .desired_rows(11)
                    .desired_width(f32::INFINITY),
            );
            if resp.changed() {
                self.mark_dirty(now);
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Тестовый текст").color(p.accent).strong(),
                        )
                        .fill(p.accent_soft)
                        .stroke(Stroke::new(1.0_f32, p.accent)),
                    )
                    .clicked()
                {
                    self.state.text = self.state.sample_text.clone();
                    self.mark_dirty(now);
                    self.show_toast("Вставлен шаблон тестового текста", now);
                }
                if ui.button("Очистить").clicked() {
                    self.state.text.clear();
                    self.mark_dirty(now);
                }
            });
        });

        studio_card(ui, p, Some("Шаблон «Тестовый текст»"), |ui| {
            ui.label(
                RichText::new("Сохраняется отдельно и не стирает домашку.")
                    .size(11.5)
                    .color(p.muted),
            );
            let sresp = ui.add(
                egui::TextEdit::multiline(&mut self.state.sample_text)
                    .desired_rows(5)
                    .desired_width(f32::INFINITY),
            );
            if sresp.changed() {
                self.mark_dirty(now);
            }
        });
    }

    fn ui_tab_paper(&mut self, ui: &mut Ui, p: Palette, now: f64) {
        let mut changed = false;

        studio_card(ui, p, Some("Формат и сетка"), |ui| {
            egui::ComboBox::from_id_salt("preset_combo")
                .selected_text(self.state.cfg.paper_preset.label())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for preset in PaperPreset::all() {
                        if ui
                            .selectable_value(
                                &mut self.state.cfg.paper_preset,
                                preset.clone(),
                                preset.label(),
                            )
                            .clicked()
                        {
                            self.state.cfg.apply_preset(preset.clone());
                            changed = true;
                        }
                    }
                });
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.paper_w, 80.0..=220.0).text("Ширина (мм)"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.paper_h, 80.0..=250.0).text("Высота (мм)"))
                .changed();
            ui.horizontal(|ui| {
                changed |= ui
                    .selectable_value(&mut self.state.cfg.grid_type, GridType::Cell, "Клетка")
                    .changed();
                changed |= ui
                    .selectable_value(&mut self.state.cfg.grid_type, GridType::Lined, "Линейка")
                    .changed();
                changed |= ui
                    .selectable_value(&mut self.state.cfg.grid_type, GridType::Blank, "Пустой")
                    .changed();
            });
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.grid_step_mm, 3.0..=15.0).text("Шаг сетки"))
                .changed();
        });

        studio_card(ui, p, Some("Поля и привязка к столу"), |ui| {
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.margin_left, 0.0..=40.0).text("Слева"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.margin_right, 0.0..=40.0).text("Справа"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.margin_top, 0.0..=40.0).text("Сверху"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.paper_origin_x, -40.0..=60.0).text("Origin X"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.paper_origin_y, -60.0..=40.0).text("Origin Y"))
                .changed();
            ui.horizontal(|ui| {
                if ui.button("К дальн.").clicked() {
                    self.state.cfg.align_back_center();
                    changed = true;
                }
                if ui.button("По центру").clicked() {
                    self.state.cfg.align_center();
                    changed = true;
                }
                if ui.button("К углу 0,0").clicked() {
                    self.state.cfg.align_origin();
                    changed = true;
                }
            });
        });

        studio_card(ui, p, Some("Автоделение высокого листа"), |ui| {
            changed |= ui
                .checkbox(
                    &mut self.state.cfg.split_enabled,
                    "Делить на P1 и P2 (сдвиг по рельсе)",
                )
                .changed();
            if self.state.cfg.split_enabled {
                changed |= ui
                    .add(egui::Slider::new(&mut self.state.cfg.split_y_mm, 80.0..=180.0).text("Зона P1"))
                    .changed();
                changed |= ui
                    .add(egui::Slider::new(&mut self.state.cfg.rail_shift_mm, 0.0..=90.0).text("Сдвиг P2"))
                    .changed();
            }
        });

        if changed {
            self.mark_dirty(now);
        }
    }

    fn ui_tab_font(&mut self, ui: &mut Ui, p: Palette, now: f64) {
        let mut changed = false;

        studio_card(ui, p, Some("Геометрия письма"), |ui| {
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.font_height_mm, 2.0..=9.0).text("Высота букв"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.line_spacing_mm, 4.0..=18.0).text("Интерлиньяж"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.letter_spacing, 0.8..=2.0).text("Между буквами"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.word_spacing, 0.3..=1.6).text("Пробел"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.slant_deg, -15.0..=25.0).text("Наклон (°)"))
                .changed();
        });

        studio_card(ui, p, Some("Очеловечивание"), |ui| {
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.jitter_xy_mm, 0.0..=0.5).text("Дрожь XY"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.jitter_scale_pct, 0.0..=12.0).text("Разброс %"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.baseline_wave_mm, 0.0..=0.6).text("Волна строки"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.word_space_jitter, 0.0..=0.4).text("Шум пробелов"))
                .changed();
            ui.horizontal(|ui| {
                ui.label("Seed:");
                changed |= ui
                    .add(egui::DragValue::new(&mut self.state.cfg.random_seed))
                    .changed();
                if ui.button("Перемешать").clicked() {
                    self.state.cfg.random_seed = self.state.cfg.random_seed.wrapping_add(137);
                    changed = true;
                }
            });
        });

        if changed {
            self.mark_dirty(now);
        }
    }

    fn ui_tab_printer(&mut self, ui: &mut Ui, p: Palette, now: f64) {
        let mut changed = false;

        studio_card(ui, p, Some("Режим безопасности"), |ui| {
            changed |= ui
                .checkbox(
                    &mut self.state.cfg.dry_run,
                    "DRY RUN (безопасный прогон над листом)",
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut self.state.cfg.disable_heaters,
                    "Выключить нагрев и обдув (M104/M140/M106 S0)",
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut self.state.cfg.disable_runout,
                    "Отключить датчик филамента (M412 S0)",
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut self.state.cfg.emit_home_xy,
                    "Добавлять G28 X Y в начало (осторожно!)",
                )
                .changed();
        });

        studio_card(ui, p, Some("Смещение ручки (pen offset)"), |ui| {
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.pen_offset_x, -50.0..=50.0).text("Offset X"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.pen_offset_y, -50.0..=50.0).text("Offset Y"))
                .changed();
            ui.add_space(4.0);
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Калибровочный квадрат 20×20 мм")
                            .color(p.accent)
                            .strong(),
                    )
                    .fill(p.accent_soft)
                    .stroke(Stroke::new(1.0_f32, p.accent)),
                )
                .clicked()
            {
                self.save_calibration_dialog(now);
            }
        });

        studio_card(ui, p, Some("Высоты Z и скорости"), |ui| {
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.z_draw, 0.0..=25.0).text("Z письма"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.z_travel, 2.0..=35.0).text("Z переезда"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.z_safe_extra, 0.0..=40.0).text("DRY RUN +Z"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.speed_draw, 400.0..=4500.0).text("Письмо"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.speed_travel, 1500.0..=12000.0).text("Переезд"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.speed_z, 300.0..=2400.0).text("Ось Z"))
                .changed();
        });

        if changed {
            self.mark_dirty(now);
        }
    }

    fn ui_tab_glyphs(&mut self, ui: &mut Ui, p: Palette, now: f64) {
        studio_card(ui, p, Some("Палитра символов"), |ui| {
            ui.horizontal_wrapped(|ui| {
                for ch in GlyphStore::all_palette_chars() {
                    let key = ch.to_string();
                    let is_sel = ch == self.selected_char;
                    let has_c = self.glyphs.has_custom(&key);
                    let txt = if has_c {
                        RichText::new(key).color(p.accent).strong()
                    } else {
                        RichText::new(key)
                    };
                    if ui.selectable_label(is_sel, txt).clicked() {
                        self.selected_char = ch;
                        self.selected_variant = 0;
                        self.active_stroke.clear();
                    }
                }
            });
        });

        studio_card(ui, p, Some("Редактор штрихов"), |ui| {
            let key = self.selected_char.to_string();
            let total_vars = self.glyphs.variant_count(&key);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "«{}» · вариант {}/{}",
                        key,
                        self.selected_variant + 1,
                        total_vars
                    ))
                    .strong(),
                );
                if ui.button("+ Вариант").clicked() {
                    self.glyphs.ensure_custom_variant(&key, total_vars);
                    self.selected_variant = total_vars;
                    self.glyphs.save_custom();
                    self.mark_dirty(now);
                }
                if total_vars > 1 && ui.button("←").clicked() {
                    self.selected_variant = (self.selected_variant + total_vars - 1) % total_vars;
                }
                if total_vars > 1 && ui.button("→").clicked() {
                    self.selected_variant = (self.selected_variant + 1) % total_vars;
                }
            });

            let side = ui.available_width().min(280.0);
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(side), Sense::drag());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 8.0, Color32::from_rgb(252, 252, 249));
            painter.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, p.card_border));

            let to_screen = |gx: f32, gy: f32| -> Pos2 {
                Pos2::new(
                    rect.left() + (gx + 0.1) * (rect.width() / 0.9),
                    rect.bottom() - (gy + 0.25) * (rect.height() / 1.45),
                )
            };
            let to_glyph = |pt: Pos2| -> [f32; 2] {
                let gx = (pt.x - rect.left()) / (rect.width() / 0.9) - 0.1;
                let gy = (rect.bottom() - pt.y) / (rect.height() / 1.45) - 0.25;
                [gx, gy]
            };

            painter.line_segment(
                [to_screen(-0.1, 0.0), to_screen(0.8, 0.0)],
                Stroke::new(1.0_f32, Color32::from_rgb(220, 38, 38)),
            );
            painter.line_segment(
                [to_screen(-0.1, 0.95), to_screen(0.8, 0.95)],
                Stroke::new(0.8_f32, Color32::from_rgb(148, 163, 184)),
            );

            let preview_variant = self
                .glyphs
                .custom
                .get(&key)
                .and_then(|v| v.get(self.selected_variant))
                .or_else(|| self.glyphs.defaults.get(&key));
            if let Some(gv) = preview_variant {
                for st in gv {
                    for w in st.windows(2) {
                        painter.line_segment(
                            [to_screen(w[0][0], w[0][1]), to_screen(w[1][0], w[1][1])],
                            Stroke::new(2.2_f32, Color32::from_rgb(29, 78, 216)),
                        );
                    }
                }
            }

            if resp.drag_started() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    self.is_drawing_glyph = true;
                    self.active_stroke.clear();
                    self.active_stroke.push(to_glyph(pos));
                }
            }
            if self.is_drawing_glyph && resp.dragged() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let g = to_glyph(pos);
                    let push = match self.active_stroke.last() {
                        Some(last) => {
                            ((g[0] - last[0]).powi(2) + (g[1] - last[1]).powi(2)).sqrt() > 0.015
                        }
                        None => true,
                    };
                    if push {
                        self.active_stroke.push(g);
                    }
                }
            }
            if self.is_drawing_glyph && resp.drag_stopped() {
                self.is_drawing_glyph = false;
                if self.active_stroke.len() >= 2 {
                    let stroke = std::mem::take(&mut self.active_stroke);
                    let gv = self
                        .glyphs
                        .ensure_custom_variant(&key, self.selected_variant);
                    gv.push(stroke);
                    self.glyphs.save_custom();
                    self.mark_dirty(now);
                } else {
                    self.active_stroke.clear();
                }
            }
            for w in self.active_stroke.windows(2) {
                painter.line_segment(
                    [to_screen(w[0][0], w[0][1]), to_screen(w[1][0], w[1][1])],
                    Stroke::new(2.5_f32, p.accent),
                );
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Очистить букву").clicked() {
                    let gv = self
                        .glyphs
                        .ensure_custom_variant(&key, self.selected_variant);
                    gv.clear();
                    self.glyphs.save_custom();
                    self.mark_dirty(now);
                }
                if ui.button("Сброс к встроенной").clicked() {
                    self.glyphs.custom.remove(&key);
                    self.glyphs.save_custom();
                    self.selected_variant = 0;
                    self.mark_dirty(now);
                }
            });
            ui.horizontal(|ui| {
                if ui.button("Экспорт (.json)").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("JSON", &["json"])
                        .set_file_name("my_handwriting.json")
                        .save_file()
                    {
                        match self.glyphs.export_json(&path) {
                            Ok(_) => self.show_toast("Почерк сохранён в JSON", now),
                            Err(e) => self.show_toast(format!("Ошибка: {}", e), now),
                        }
                    }
                }
                if ui.button("Импорт (.json)").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("JSON", &["json"])
                        .pick_file()
                    {
                        match self.glyphs.import_json(&path) {
                            Ok(n) => {
                                self.mark_dirty(now);
                                self.show_toast(format!("Загружено букв: {}", n), now);
                            }
                            Err(e) => self.show_toast(format!("Ошибка: {}", e), now),
                        }
                    }
                }
            });
        });
    }
}
