use crate::config::{load_state, save_state, GridType, PaperPreset, SavedState};
use crate::gcode::{
    build_calibration_box, build_gcode, compute_stats, filter_strokes, generate_strokes,
    validate_bed, BedStroke, ViewMode,
};
use crate::glyphs::GlyphStore;
use egui::{
    Color32, ColorImage, FontId, Frame, Margin, Pos2, Rect, RichText, Rounding, Sense, Stroke,
    TextureHandle, TextureOptions, Ui, Vec2,
};

const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavSection {
    Notebook,
    Handwriting,
    Settings,
}

#[derive(Clone, Copy)]
struct Theme {
    sidebar_bg: Color32,
    mid_bg: Color32,
    canvas_bg: Color32,
    dot_col: Color32,
    card_bg: Color32,
    card_border: Color32,
    shadow: Color32,
    input_bg: Color32,
    text: Color32,
    muted: Color32,
    emerald: Color32,
    emerald_soft: Color32,
    emerald_border: Color32,
    blue: Color32,
    purple: Color32,
    orange: Color32,
    err: Color32,
    err_soft: Color32,
    err_border: Color32,
    paper_bg: Color32,
    grid_line: Color32,
    margin_red: Color32,
    travel_col: Color32,
}

impl Theme {
    fn from_dark(dark: bool) -> Self {
        if dark {
            Self {
                sidebar_bg: Color32::from_rgb(17, 24, 39),
                mid_bg: Color32::from_rgb(13, 18, 30),
                canvas_bg: Color32::from_rgb(10, 14, 23),
                dot_col: Color32::from_rgb(35, 46, 66),
                card_bg: Color32::from_rgb(22, 31, 48),
                card_border: Color32::from_rgb(40, 52, 74),
                shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 70),
                input_bg: Color32::from_rgb(15, 22, 35),
                text: Color32::from_rgb(241, 245, 249),
                muted: Color32::from_rgb(148, 163, 184),
                emerald: Color32::from_rgb(16, 185, 129),
                emerald_soft: Color32::from_rgba_unmultiplied(16, 185, 129, 34),
                emerald_border: Color32::from_rgba_unmultiplied(16, 185, 129, 110),
                blue: Color32::from_rgb(37, 99, 235),
                purple: Color32::from_rgb(168, 85, 247),
                orange: Color32::from_rgb(245, 158, 11),
                err: Color32::from_rgb(248, 113, 113),
                err_soft: Color32::from_rgba_unmultiplied(239, 68, 68, 36),
                err_border: Color32::from_rgba_unmultiplied(239, 68, 68, 120),
                paper_bg: Color32::from_rgb(252, 252, 250),
                grid_line: Color32::from_rgb(205, 219, 236),
                margin_red: Color32::from_rgba_unmultiplied(239, 68, 68, 130),
                travel_col: Color32::from_rgba_unmultiplied(148, 163, 184, 150),
            }
        } else {
            Self {
                sidebar_bg: Color32::from_rgb(255, 255, 255),
                mid_bg: Color32::from_rgb(243, 246, 250),
                canvas_bg: Color32::from_rgb(239, 243, 248),
                dot_col: Color32::from_rgb(214, 222, 232),
                card_bg: Color32::from_rgb(255, 255, 255),
                card_border: Color32::from_rgb(226, 232, 240),
                shadow: Color32::from_rgba_unmultiplied(15, 23, 42, 18),
                input_bg: Color32::from_rgb(246, 248, 251),
                text: Color32::from_rgb(15, 23, 42),
                muted: Color32::from_rgb(100, 116, 139),
                emerald: Color32::from_rgb(5, 150, 105),
                emerald_soft: Color32::from_rgb(230, 247, 240),
                emerald_border: Color32::from_rgb(167, 230, 206),
                blue: Color32::from_rgb(37, 99, 235),
                purple: Color32::from_rgb(124, 58, 237),
                orange: Color32::from_rgb(245, 158, 11),
                err: Color32::from_rgb(185, 28, 28),
                err_soft: Color32::from_rgb(254, 226, 226),
                err_border: Color32::from_rgb(252, 165, 165),
                paper_bg: Color32::from_rgb(255, 255, 255),
                grid_line: Color32::from_rgb(216, 227, 240),
                margin_red: Color32::from_rgba_unmultiplied(239, 68, 68, 125),
                travel_col: Color32::from_rgba_unmultiplied(100, 116, 139, 120),
            }
        }
    }
}

pub struct HandwriterApp {
    state: SavedState,
    glyphs: GlyphStore,
    nav: NavSection,
    view_mode: ViewMode,
    show_travels: bool,
    cached_strokes: Vec<BedStroke>,
    dirty: bool,
    save_timer: f64,
    toast: Option<(String, f64)>,
    icon_tex: Option<TextureHandle>,

    zoom: f32,
    pan: Vec2,

    selected_char: char,
    selected_variant: usize,
    active_stroke: Vec<[f32; 2]>,
    is_drawing_glyph: bool,
}

impl HandwriterApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let state = load_state();
        let glyphs = GlyphStore::load();
        apply_theme(&cc.egui_ctx, state.dark_theme);
        let icon_tex = load_icon_texture(&cc.egui_ctx);
        let cached_strokes = generate_strokes(&state.text, &state.cfg, &glyphs);
        Self {
            state,
            glyphs,
            nav: NavSection::Notebook,
            view_mode: ViewMode::All,
            show_travels: false,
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
        self.toast = Some((msg.into(), now + 3.0));
    }

    fn mark_dirty(&mut self, now: f64) {
        self.dirty = true;
        self.save_timer = now + 0.35;
    }

    fn save_gcode_dialog(&mut self, part: Option<u8>, now: f64) {
        let (title, default_name, filtered): (&str, &str, Vec<&BedStroke>) = match part {
            Some(1) => (
                "Part 1 (Top)",
                "part1.gcode",
                filter_strokes(&self.cached_strokes, ViewMode::Part1),
            ),
            Some(2) => (
                "Part 2 (Bottom + Rail Shift)",
                "part2.gcode",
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
    Some(ctx.load_texture("a1_icon", color_img, TextureOptions::LINEAR))
}

fn apply_theme(ctx: &egui::Context, dark: bool) {
    let t = Theme::from_dark(dark);
    let mut style = (*ctx.style()).clone();
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    v.panel_fill = t.mid_bg;
    v.window_fill = t.card_bg;
    v.extreme_bg_color = t.input_bg;
    v.faint_bg_color = t.mid_bg;
    v.selection.bg_fill = t.emerald;
    v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

    v.widgets.noninteractive.bg_fill = t.card_bg;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, t.card_border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, t.text);
    v.widgets.noninteractive.rounding = Rounding::same(8.0);

    v.widgets.inactive.bg_fill = t.input_bg;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, t.card_border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, t.text);
    v.widgets.inactive.rounding = Rounding::same(8.0);

    v.widgets.hovered.bg_fill = t.emerald_soft;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, t.emerald_border);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, t.text);
    v.widgets.hovered.rounding = Rounding::same(8.0);

    v.widgets.active.bg_fill = t.emerald;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, t.emerald);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.widgets.active.rounding = Rounding::same(8.0);

    style.visuals = v;
    style.spacing.item_spacing = Vec2::new(7.0, 7.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.5);
    ctx.set_style(style);
}

fn white_card(ui: &mut Ui, t: Theme, add_contents: impl FnOnce(&mut Ui)) {
    Frame::none()
        .fill(t.card_bg)
        .stroke(Stroke::new(1.0_f32, t.card_border))
        .rounding(Rounding::same(14.0))
        .inner_margin(Margin::same(12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
    ui.add_space(6.0);
}

fn nav_button(ui: &mut Ui, t: Theme, selected: bool, label: &str) -> bool {
    let fill = if selected {
        t.emerald_soft
    } else {
        Color32::TRANSPARENT
    };
    let fg = if selected { t.emerald } else { t.muted };
    let border = if selected {
        Stroke::new(1.0_f32, t.emerald_border)
    } else {
        Stroke::NONE
    };
    let resp = ui.add_sized(
        Vec2::new(ui.available_width(), 36.0),
        egui::Button::new(RichText::new(label).size(13.0).strong().color(fg))
            .fill(fill)
            .stroke(border)
            .rounding(Rounding::same(10.0)),
    );
    resp.clicked()
}

fn top_pill(ui: &mut Ui, t: Theme, selected: bool, label: &str) -> bool {
    let fill = if selected {
        t.emerald_soft
    } else {
        Color32::TRANSPARENT
    };
    let fg = if selected { t.emerald } else { t.muted };
    let border = if selected {
        Stroke::new(1.0_f32, t.emerald_border)
    } else {
        Stroke::NONE
    };
    ui.add(
        egui::Button::new(RichText::new(label).size(12.0).strong().color(fg))
            .fill(fill)
            .stroke(border)
            .rounding(Rounding::same(16.0)),
    )
    .clicked()
}

fn toggle_switch(ui: &mut Ui, on: &mut bool, accent: Color32) -> bool {
    let desired = Vec2::new(36.0, 20.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let bg = if *on {
        accent
    } else {
        Color32::from_rgb(180, 190, 205)
    };
    ui.painter().rect_filled(rect, 10.0, bg);
    let knob_x = if *on {
        rect.right() - 10.0
    } else {
        rect.left() + 10.0
    };
    ui.painter()
        .circle_filled(Pos2::new(knob_x, rect.center().y), 7.5, Color32::WHITE);
    resp.changed()
}

fn draw_dashed_rect(painter: &egui::Painter, rect: Rect, stroke: Stroke, dash: f32, gap: f32) {
    let edges = [
        (rect.left_top(), rect.right_top()),
        (rect.right_top(), rect.right_bottom()),
        (rect.right_bottom(), rect.left_bottom()),
        (rect.left_bottom(), rect.left_top()),
    ];
    for (a, b) in edges {
        draw_dashed_line(painter, a, b, stroke, dash, gap);
    }
}

fn draw_dashed_line(
    painter: &egui::Painter,
    a: Pos2,
    b: Pos2,
    stroke: Stroke,
    dash: f32,
    gap: f32,
) {
    let dir = b - a;
    let len = dir.length();
    if len <= 0.001 {
        return;
    }
    let step = dir / len;
    let mut dist = 0.0;
    while dist < len {
        let end = (dist + dash).min(len);
        painter.line_segment([a + step * dist, a + step * end], stroke);
        dist += dash + gap;
    }
}

fn compact_num(ui: &mut Ui, label: &str, val: &mut f32, range: std::ops::RangeInclusive<f32>, t: Theme) -> bool {
    let mut changed = false;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(RichText::new(label).size(10.5).color(t.muted));
        let r = ui.add_sized(
            Vec2::new(ui.available_width(), 26.0),
            egui::DragValue::new(val)
                .range(range)
                .speed(0.1)
                .max_decimals(2),
        );
        changed = r.changed();
    });
    changed
}

fn humanize_slider(
    ui: &mut Ui,
    t: Theme,
    label: &str,
    val: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    unit: &str,
    decimals: usize,
) -> bool {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.0).color(t.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{:.*}{}", decimals, *val, unit))
                    .size(11.5)
                    .strong()
                    .color(t.emerald),
            );
        });
    });
    let old_w = ui.spacing().slider_width;
    ui.spacing_mut().slider_width = ui.available_width();
    let changed = ui.add(egui::Slider::new(val, range).show_value(false)).changed();
    ui.spacing_mut().slider_width = old_w;
    changed
}

impl eframe::App for HandwriterApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);
        let t = Theme::from_dark(self.state.dark_theme);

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
        let stats = compute_stats(&self.cached_strokes, &self.state.cfg);

        // 1. LEFT NAVIGATION SIDEBAR (exact v3.2 proportions!)
        egui::SidePanel::left("nav_sidebar")
            .resizable(false)
            .exact_width(214.0)
            .frame(
                Frame::none()
                    .fill(t.sidebar_bg)
                    .stroke(Stroke::new(1.0_f32, t.card_border))
                    .inner_margin(Margin::same(14.0)),
            )
            .show(ctx, |ui| {
                // Brand header with emerald-cyan icon
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.icon_tex {
                        ui.add(
                            egui::Image::new(tex)
                                .fit_to_exact_size(Vec2::splat(38.0))
                                .rounding(Rounding::same(10.0)),
                        );
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(
                            RichText::new("A1 Handwriter")
                                .size(14.0)
                                .strong()
                                .color(t.text),
                        );
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Bambu A1 mini")
                                    .size(10.5)
                                    .color(t.muted),
                            );
                            Frame::none()
                                .fill(t.emerald_soft)
                                .rounding(Rounding::same(6.0))
                                .inner_margin(Margin::symmetric(5.0, 1.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("v4.1")
                                            .size(9.5)
                                            .strong()
                                            .color(t.emerald),
                                    );
                                });
                        });
                    });
                });

                ui.add_space(18.0);

                if nav_button(ui, t, self.nav == NavSection::Notebook, "Тетрадь и текст") {
                    self.nav = NavSection::Notebook;
                }
                if nav_button(ui, t, self.nav == NavSection::Handwriting, "Мой почерк") {
                    self.nav = NavSection::Handwriting;
                }
                if nav_button(
                    ui,
                    t,
                    self.nav == NavSection::Settings,
                    "Настройки A1 mini",
                ) {
                    self.nav = NavSection::Settings;
                }

                // Bottom DRY RUN pill + Theme switch
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    // Theme toggle card
                    Frame::none()
                        .fill(t.input_bg)
                        .stroke(Stroke::new(1.0_f32, t.card_border))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::symmetric(10.0, 8.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let label = if self.state.dark_theme {
                                    "Тёмная тема"
                                } else {
                                    "Светлая тема"
                                };
                                ui.label(RichText::new(label).size(12.0).color(t.text));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let mut light = !self.state.dark_theme;
                                        if toggle_switch(ui, &mut light, t.emerald) {
                                            self.state.dark_theme = !light;
                                            apply_theme(ctx, self.state.dark_theme);
                                            self.mark_dirty(now);
                                        }
                                    },
                                );
                            });
                        });

                    ui.add_space(6.0);

                    // DRY RUN toggle pill
                    let (dr_bg, dr_bd, dr_fg, dr_txt) = if self.state.cfg.dry_run {
                        (t.emerald_soft, t.emerald_border, t.emerald, "● DRY RUN: ВКЛ")
                    } else {
                        (t.err_soft, t.err_border, t.err, "● DRY RUN: ВЫКЛ")
                    };
                    if ui
                        .add_sized(
                            Vec2::new(ui.available_width(), 34.0),
                            egui::Button::new(
                                RichText::new(dr_txt).size(12.0).strong().color(dr_fg),
                            )
                            .fill(dr_bg)
                            .stroke(Stroke::new(1.0_f32, dr_bd))
                            .rounding(Rounding::same(10.0)),
                        )
                        .clicked()
                    {
                        self.state.cfg.dry_run = !self.state.cfg.dry_run;
                        self.mark_dirty(now);
                    }
                });
            });

        // 2. MIDDLE CONTROLS COLUMN (exact v3.2 stacked white cards!)
        egui::SidePanel::left("controls_column")
            .resizable(true)
            .default_width(345.0)
            .min_width(305.0)
            .frame(Frame::none().fill(t.mid_bg).inner_margin(Margin::same(12.0)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.nav {
                        NavSection::Notebook => self.ui_notebook_column(ui, t, now),
                        NavSection::Handwriting => self.ui_handwriting_column(ui, t, now),
                        NavSection::Settings => self.ui_settings_column(ui, t, now),
                    });
            });

        // 3. RIGHT PREVIEW CANVAS (dot grid, floating pills, bottom status bar)
        egui::CentralPanel::default()
            .frame(Frame::none().fill(t.canvas_bg))
            .show(ctx, |ui| {
                let full_rect = ui.max_rect();
                let bottom_h = 40.0;
                let canvas_rect = Rect::from_min_max(
                    full_rect.min,
                    Pos2::new(full_rect.max.x, full_rect.max.y - bottom_h),
                );
                let bottom_rect = Rect::from_min_max(
                    Pos2::new(full_rect.min.x, full_rect.max.y - bottom_h),
                    full_rect.max,
                );

                // Interactive drag/zoom area
                let resp = ui.allocate_rect(canvas_rect, Sense::click_and_drag());
                if resp.dragged() {
                    self.pan += resp.drag_delta();
                }
                if resp.hovered() {
                    let scroll = ui.input(|i| i.raw_scroll_delta.y);
                    if scroll.abs() > 0.01 {
                        let factor = if scroll > 0.0 { 1.12 } else { 1.0 / 1.12 };
                        self.zoom = (self.zoom * factor).clamp(0.4, 5.0);
                    }
                }

                let painter = ui.painter_at(canvas_rect);

                // Dot-grid background (matching v3.2!)
                let dot_step = 20.0;
                let mut gx = canvas_rect.left() + 10.0;
                while gx < canvas_rect.right() {
                    let mut gy = canvas_rect.top() + 10.0;
                    while gy < canvas_rect.bottom() {
                        painter.circle_filled(Pos2::new(gx, gy), 1.0, t.dot_col);
                        gy += dot_step;
                    }
                    gx += dot_step;
                }

                let cfg = &self.state.cfg;
                let base_scale = ((canvas_rect.width() - 90.0) / cfg.bed_w)
                    .min((canvas_rect.height() - 120.0) / cfg.bed_h)
                    .max(0.5);
                let scale = base_scale * self.zoom;
                let center = canvas_rect.center() + Vec2::new(0.0, 14.0) + self.pan;

                let bed_to_screen = |bx: f32, by: f32| -> Pos2 {
                    Pos2::new(
                        center.x + (bx - cfg.bed_w * 0.5) * scale,
                        center.y - (by - cfg.bed_h * 0.5) * scale,
                    )
                };

                // Paper sheet with soft shadow (drawn under dashed bed border like v3.2)
                let p_tl = bed_to_screen(cfg.paper_origin_x, cfg.paper_origin_y + cfg.paper_h);
                let p_br = bed_to_screen(cfg.paper_origin_x + cfg.paper_w, cfg.paper_origin_y);
                let paper_rect = Rect::from_two_pos(p_tl, p_br);
                painter.rect_filled(paper_rect.translate(Vec2::new(0.0, 6.0)), 2.0, t.shadow);
                painter.rect_filled(paper_rect, 2.0, t.paper_bg);
                painter.rect_stroke(
                    paper_rect,
                    2.0,
                    Stroke::new(1.0_f32, Color32::from_rgb(203, 213, 225)),
                );

                // Notebook grid (cells/lines)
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
                                Stroke::new(0.6_f32, t.grid_line),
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
                                Stroke::new(0.6_f32, t.grid_line),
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
                                Stroke::new(0.75_f32, t.grid_line),
                            );
                            y += step;
                        }
                    }
                    GridType::Blank => {}
                }

                // Classic red right notebook margin line
                if cfg.margin_right > 4.0 && cfg.margin_right < cfg.paper_w {
                    let mx = cfg.paper_origin_x + cfg.paper_w - cfg.margin_right;
                    painter.line_segment(
                        [
                            bed_to_screen(mx, cfg.paper_origin_y),
                            bed_to_screen(mx, cfg.paper_origin_y + cfg.paper_h),
                        ],
                        Stroke::new(1.0_f32, t.margin_red),
                    );
                }

                // Travel lines toggle (Перелёты)
                let visible = filter_strokes(&self.cached_strokes, self.view_mode);
                if self.show_travels {
                    let mut prev_end: Option<[f32; 2]> = None;
                    for s in &visible {
                        if let Some(p0) = s.points.first() {
                            if let Some(pr) = prev_end {
                                draw_dashed_line(
                                    &painter,
                                    bed_to_screen(pr[0], pr[1]),
                                    bed_to_screen(p0[0], p0[1]),
                                    Stroke::new(0.8_f32, t.travel_col),
                                    4.0,
                                    4.0,
                                );
                            }
                        }
                        if let Some(last) = s.points.last() {
                            prev_end = Some(*last);
                        }
                    }
                }

                // Blue ballpoint ink strokes
                let ink_p1 = Color32::from_rgb(29, 78, 216);
                let ink_p2 = Color32::from_rgb(13, 148, 136);
                for s in &visible {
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

                // Green dashed A1 mini bed rectangle (180x180 mm)
                let bed_tl = bed_to_screen(0.0, cfg.bed_h);
                let bed_br = bed_to_screen(cfg.bed_w, 0.0);
                let bed_rect = Rect::from_two_pos(bed_tl, bed_br);
                draw_dashed_rect(
                    &painter,
                    bed_rect,
                    Stroke::new(1.6_f32, t.emerald),
                    6.0,
                    4.0,
                );
                painter.text(
                    Pos2::new(bed_rect.left(), bed_rect.top() - 6.0),
                    egui::Align2::LEFT_BOTTOM,
                    format!("Стол A1 mini  {:.0}×{:.0} мм", cfg.bed_w, cfg.bed_h),
                    FontId::proportional(11.5),
                    t.emerald,
                );

                // Purple dashed split line (part1 / part2)
                if cfg.split_enabled {
                    let sy = cfg.bed_h - cfg.split_y_mm;
                    let a = bed_to_screen(0.0, sy);
                    let b = bed_to_screen(cfg.bed_w, sy);
                    draw_dashed_line(&painter, a, b, Stroke::new(1.2_f32, t.purple), 6.0, 4.0);
                    painter.text(
                        Pos2::new(b.x - 4.0, b.y - 4.0),
                        egui::Align2::RIGHT_BOTTOM,
                        "Линия сдвига (part1 / part2)",
                        FontId::proportional(10.5),
                        t.purple,
                    );
                }

                // Orange dashed pen-reach zone (pen_offset)
                if cfg.pen_offset_x.abs() > 0.05 || cfg.pen_offset_y.abs() > 0.05 {
                    let r_tl = bed_to_screen(cfg.pen_offset_x, cfg.bed_h + cfg.pen_offset_y);
                    let r_br = bed_to_screen(cfg.bed_w + cfg.pen_offset_x, cfg.pen_offset_y);
                    let reach_rect = Rect::from_two_pos(r_tl, r_br);
                    draw_dashed_rect(
                        &painter,
                        reach_rect,
                        Stroke::new(1.3_f32, t.orange),
                        6.0,
                        4.0,
                    );
                    painter.text(
                        Pos2::new(reach_rect.left() + 4.0, reach_rect.bottom() + 4.0),
                        egui::Align2::LEFT_TOP,
                        format!(
                            "Зона ручки (offset {:.0}, {:.0})",
                            cfg.pen_offset_x, cfg.pen_offset_y
                        ),
                        FontId::proportional(10.5),
                        t.orange,
                    );
                }

                // Floating top-left view pills
                egui::Area::new(egui::Id::new("float_view_pills"))
                    .fixed_pos(Pos2::new(canvas_rect.left() + 18.0, canvas_rect.top() + 16.0))
                    .show(ctx, |ui| {
                        Frame::none()
                            .fill(t.card_bg)
                            .stroke(Stroke::new(1.0_f32, t.card_border))
                            .rounding(Rounding::same(22.0))
                            .inner_margin(Margin::symmetric(8.0, 5.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if top_pill(ui, t, self.view_mode == ViewMode::All, "Весь лист")
                                    {
                                        self.view_mode = ViewMode::All;
                                    }
                                    if top_pill(
                                        ui,
                                        t,
                                        self.view_mode == ViewMode::Part1,
                                        "Часть 1",
                                    ) {
                                        self.view_mode = ViewMode::Part1;
                                    }
                                    if top_pill(
                                        ui,
                                        t,
                                        self.view_mode == ViewMode::Part2,
                                        "Часть 2 (+сдвиг)",
                                    ) {
                                        self.view_mode = ViewMode::Part2;
                                    }
                                    if top_pill(ui, t, self.show_travels, "Перелёты") {
                                        self.show_travels = !self.show_travels;
                                    }
                                });
                            });
                    });

                // Floating top-right zoom pills
                egui::Area::new(egui::Id::new("float_zoom_pills"))
                    .anchor(egui::Align2::RIGHT_TOP, Vec2::new(-18.0, 16.0))
                    .show(ctx, |ui| {
                        Frame::none()
                            .fill(t.card_bg)
                            .stroke(Stroke::new(1.0_f32, t.card_border))
                            .rounding(Rounding::same(22.0))
                            .inner_margin(Margin::symmetric(8.0, 5.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(egui::Button::new("−").frame(false))
                                        .clicked()
                                    {
                                        self.zoom = (self.zoom / 1.15).clamp(0.4, 5.0);
                                    }
                                    ui.label(
                                        RichText::new(format!("{:.0}%", self.zoom * 100.0))
                                            .size(12.0)
                                            .strong()
                                            .color(t.text),
                                    );
                                    if ui
                                        .add(egui::Button::new("+").frame(false))
                                        .clicked()
                                    {
                                        self.zoom = (self.zoom * 1.15).clamp(0.4, 5.0);
                                    }
                                    if ui
                                        .add(egui::Button::new("Сброс").frame(false))
                                        .clicked()
                                    {
                                        self.zoom = 1.0;
                                        self.pan = Vec2::ZERO;
                                    }
                                });
                            });
                    });

                // Bottom status bar (exact v3.2!)
                let bp = ui.painter_at(bottom_rect);
                bp.rect_filled(bottom_rect, 0.0, t.card_bg);
                bp.line_segment(
                    [bottom_rect.left_top(), bottom_rect.right_top()],
                    Stroke::new(1.0_f32, t.card_border),
                );
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(
                    bottom_rect.shrink2(Vec2::new(16.0, 6.0)),
                ));
                child.horizontal_centered(|ui| {
                    let info = if let Some((msg, expire)) = &self.toast {
                        if now < *expire {
                            msg.clone()
                        } else {
                            self.toast = None;
                            format!(
                                "Штрихов: {}  •  Письмо: {:.0} мм  •  ≈ {:.1} мин  •  P1/P2: {}/{}",
                                validation.stroke_count,
                                stats.draw_mm,
                                stats.est_min,
                                stats.p1_count,
                                stats.p2_count
                            )
                        }
                    } else {
                        format!(
                            "Штрихов: {}  •  Письмо: {:.0} мм  •  ≈ {:.1} мин  •  P1/P2: {}/{}",
                            validation.stroke_count,
                            stats.draw_mm,
                            stats.est_min,
                            stats.p1_count,
                            stats.p2_count
                        )
                    };
                    ui.label(RichText::new(info).size(11.5).color(t.muted));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (bg, bd, fg) = if validation.ok {
                            (t.emerald_soft, t.emerald_border, t.emerald)
                        } else {
                            (t.err_soft, t.err_border, t.err)
                        };
                        Frame::none()
                            .fill(bg)
                            .stroke(Stroke::new(1.0_f32, bd))
                            .rounding(Rounding::same(14.0))
                            .inner_margin(Margin::symmetric(10.0, 3.0))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(&validation.message)
                                        .size(11.5)
                                        .strong()
                                        .color(fg),
                                );
                            });
                    });
                });
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        save_state(&self.state);
    }
}

impl HandwriterApp {
    fn ui_notebook_column(&mut self, ui: &mut Ui, t: Theme, now: f64) {
        let mut changed = false;

        // Card 1: ТЕКСТ ДОМАШКИ
        white_card(ui, t, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("ТЕКСТ ДОМАШКИ").size(11.0).strong().color(t.muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let chars = self.state.text.chars().count();
                    ui.label(
                        RichText::new(format!("{} СИМВ.", chars))
                            .size(10.5)
                            .color(t.muted),
                    );
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Тестовый текст").size(11.0).color(t.text),
                            )
                            .fill(t.input_bg)
                            .rounding(Rounding::same(8.0)),
                        )
                        .clicked()
                    {
                        self.state.text = self.state.sample_text.clone();
                        changed = true;
                        self.show_toast("Вставлен тестовый текст", now);
                    }
                });
            });
            ui.add_space(4.0);
            if ui
                .add(
                    egui::TextEdit::multiline(&mut self.state.text)
                        .desired_rows(6)
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                changed = true;
            }
        });

        // Card 2: ЛИСТ И РАЗМЕТКА
        white_card(ui, t, |ui| {
            ui.label(RichText::new("ЛИСТ И РАЗМЕТКА").size(11.0).strong().color(t.muted));
            ui.add_space(4.0);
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

            ui.add_space(4.0);
            ui.columns(3, |cols| {
                if cols[0]
                    .add_sized(
                        Vec2::new(cols[0].available_width(), 28.0),
                        egui::Button::new(RichText::new("К дальн.").size(11.5)),
                    )
                    .clicked()
                {
                    self.state.cfg.align_back_center();
                    changed = true;
                }
                if cols[1]
                    .add_sized(
                        Vec2::new(cols[1].available_width(), 28.0),
                        egui::Button::new(RichText::new("По центру").size(11.5)),
                    )
                    .clicked()
                {
                    self.state.cfg.align_center();
                    changed = true;
                }
                if cols[2]
                    .add_sized(
                        Vec2::new(cols[2].available_width(), 28.0),
                        egui::Button::new(RichText::new("К углу 0,0").size(11.5)),
                    )
                    .clicked()
                {
                    self.state.cfg.align_origin();
                    changed = true;
                }
            });

            ui.add_space(4.0);
            ui.columns(3, |cols| {
                changed |= compact_num(
                    &mut cols[0],
                    "Буквы, мм",
                    &mut self.state.cfg.font_height_mm,
                    2.0..=10.0,
                    t,
                );
                changed |= compact_num(
                    &mut cols[1],
                    "Строка, мм",
                    &mut self.state.cfg.line_spacing_mm,
                    4.0..=20.0,
                    t,
                );
                changed |= compact_num(
                    &mut cols[2],
                    "Интервал",
                    &mut self.state.cfg.letter_spacing,
                    0.8..=2.2,
                    t,
                );
            });
            ui.columns(3, |cols| {
                changed |= compact_num(
                    &mut cols[0],
                    "Слева, мм",
                    &mut self.state.cfg.margin_left,
                    0.0..=50.0,
                    t,
                );
                changed |= compact_num(
                    &mut cols[1],
                    "Поле, мм",
                    &mut self.state.cfg.margin_right,
                    0.0..=50.0,
                    t,
                );
                changed |= compact_num(
                    &mut cols[2],
                    "Сверху, мм",
                    &mut self.state.cfg.margin_top,
                    0.0..=50.0,
                    t,
                );
            });
        });

        // Card 3: ЖИВОЙ ПОЧЕРК (HUMANIZE)
        white_card(ui, t, |ui| {
            ui.label(
                RichText::new("ЖИВОЙ ПОЧЕРК (HUMANIZE)")
                    .size(11.0)
                    .strong()
                    .color(t.muted),
            );
            ui.add_space(4.0);
            changed |= humanize_slider(
                ui,
                t,
                "Наклон",
                &mut self.state.cfg.slant_deg,
                -15.0..=25.0,
                "°",
                0,
            );
            changed |= humanize_slider(
                ui,
                t,
                "Дрожание XY",
                &mut self.state.cfg.jitter_xy_mm,
                0.0..=0.5,
                " мм",
                2,
            );
            changed |= humanize_slider(
                ui,
                t,
                "Разброс размера",
                &mut self.state.cfg.jitter_scale_pct,
                0.0..=12.0,
                "%",
                0,
            );
            changed |= humanize_slider(
                ui,
                t,
                "Волна строки",
                &mut self.state.cfg.baseline_wave_mm,
                0.0..=0.6,
                " мм",
                2,
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Вариант:").size(12.0).color(t.muted));
                changed |= ui
                    .add(egui::DragValue::new(&mut self.state.cfg.random_seed))
                    .changed();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Перемешать").clicked() {
                        self.state.cfg.random_seed = self.state.cfg.random_seed.wrapping_add(137);
                        changed = true;
                    }
                });
            });
        });

        // Card 4: ЭКСПОРТ ДЛЯ A1 MINI
        white_card(ui, t, |ui| {
            ui.label(
                RichText::new("ЭКСПОРТ ДЛЯ A1 MINI")
                    .size(11.0)
                    .strong()
                    .color(t.muted),
            );
            ui.add_space(4.0);
            ui.columns(2, |cols| {
                if cols[0]
                    .add_sized(
                        Vec2::new(cols[0].available_width(), 38.0),
                        egui::Button::new(
                            RichText::new("part1.gcode (верх)")
                                .color(Color32::WHITE)
                                .strong(),
                        )
                        .fill(Color32::from_rgb(5, 150, 105))
                        .stroke(Stroke::NONE)
                        .rounding(Rounding::same(10.0)),
                    )
                    .clicked()
                {
                    self.save_gcode_dialog(Some(1), now);
                }
                if cols[1]
                    .add_sized(
                        Vec2::new(cols[1].available_width(), 38.0),
                        egui::Button::new(
                            RichText::new("part2.gcode (низ)")
                                .color(Color32::WHITE)
                                .strong(),
                        )
                        .fill(t.blue)
                        .stroke(Stroke::NONE)
                        .rounding(Rounding::same(10.0)),
                    )
                    .clicked()
                {
                    self.save_gcode_dialog(Some(2), now);
                }
            });
            ui.add_space(4.0);
            if ui
                .add_sized(
                    Vec2::new(ui.available_width(), 30.0),
                    egui::Button::new(
                        RichText::new("calibration_box_20mm.gcode")
                            .size(11.5)
                            .color(t.text),
                    )
                    .fill(t.input_bg)
                    .rounding(Rounding::same(8.0)),
                )
                .clicked()
            {
                self.save_calibration_dialog(now);
            }
        });

        if changed {
            self.mark_dirty(now);
        }
    }

    fn ui_handwriting_column(&mut self, ui: &mut Ui, t: Theme, now: f64) {
        white_card(ui, t, |ui| {
            ui.label(RichText::new("ПАЛИТРА СИМВОЛОВ").size(11.0).strong().color(t.muted));
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for ch in GlyphStore::all_palette_chars() {
                    let key = ch.to_string();
                    let is_sel = ch == self.selected_char;
                    let has_c = self.glyphs.has_custom(&key);
                    let txt = if has_c {
                        RichText::new(key).color(t.emerald).strong()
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

        white_card(ui, t, |ui| {
            let key = self.selected_char.to_string();
            let total_vars = self.glyphs.variant_count(&key);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "БУКВА «{}» · ВАРИАНТ {}/{}",
                        key,
                        self.selected_variant + 1,
                        total_vars
                    ))
                    .size(11.0)
                    .strong()
                    .color(t.muted),
                );
                if ui.button("+").clicked() {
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
            painter.rect_filled(rect, 10.0, t.paper_bg);
            painter.rect_stroke(rect, 10.0, Stroke::new(1.0_f32, t.card_border));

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
                Stroke::new(1.0_f32, t.margin_red),
            );
            painter.line_segment(
                [to_screen(-0.1, 0.95), to_screen(0.8, 0.95)],
                Stroke::new(0.8_f32, t.grid_line),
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
                    Stroke::new(2.5_f32, t.emerald),
                );
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Очистить").clicked() {
                    let gv = self
                        .glyphs
                        .ensure_custom_variant(&key, self.selected_variant);
                    gv.clear();
                    self.glyphs.save_custom();
                    self.mark_dirty(now);
                }
                if ui.button("Сброс буквы").clicked() {
                    self.glyphs.custom.remove(&key);
                    self.glyphs.save_custom();
                    self.selected_variant = 0;
                    self.mark_dirty(now);
                }
            });
            ui.horizontal(|ui| {
                if ui.button("Экспорт JSON").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("JSON", &["json"])
                        .set_file_name("my_handwriting.json")
                        .save_file()
                    {
                        match self.glyphs.export_json(&p) {
                            Ok(_) => self.show_toast("Почерк сохранён в JSON", now),
                            Err(e) => self.show_toast(format!("Ошибка: {}", e), now),
                        }
                    }
                }
                if ui.button("Импорт JSON").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("JSON", &["json"])
                        .pick_file()
                    {
                        match self.glyphs.import_json(&p) {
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

    fn ui_settings_column(&mut self, ui: &mut Ui, t: Theme, now: f64) {
        let mut changed = false;

        white_card(ui, t, |ui| {
            ui.label(
                RichText::new("СМЕЩЕНИЕ РУЧКИ (PEN OFFSET)")
                    .size(11.0)
                    .strong()
                    .color(t.muted),
            );
            ui.columns(2, |cols| {
                changed |= compact_num(
                    &mut cols[0],
                    "Offset X (мм)",
                    &mut self.state.cfg.pen_offset_x,
                    -60.0..=60.0,
                    t,
                );
                changed |= compact_num(
                    &mut cols[1],
                    "Offset Y (мм)",
                    &mut self.state.cfg.pen_offset_y,
                    -60.0..=60.0,
                    t,
                );
            });
        });

        white_card(ui, t, |ui| {
            ui.label(RichText::new("ПОЗИЦИЯ ЛИСТА И СЕТКА").size(11.0).strong().color(t.muted));
            ui.columns(2, |cols| {
                changed |= compact_num(
                    &mut cols[0],
                    "Origin X (мм)",
                    &mut self.state.cfg.paper_origin_x,
                    -60.0..=60.0,
                    t,
                );
                changed |= compact_num(
                    &mut cols[1],
                    "Origin Y (мм)",
                    &mut self.state.cfg.paper_origin_y,
                    -60.0..=60.0,
                    t,
                );
            });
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
                .checkbox(
                    &mut self.state.cfg.split_enabled,
                    "Делить высокий лист на P1 и P2",
                )
                .changed();
            if self.state.cfg.split_enabled {
                ui.columns(2, |cols| {
                    changed |= compact_num(
                        &mut cols[0],
                        "Зона P1 (мм)",
                        &mut self.state.cfg.split_y_mm,
                        80.0..=180.0,
                        t,
                    );
                    changed |= compact_num(
                        &mut cols[1],
                        "Сдвиг P2 (мм)",
                        &mut self.state.cfg.rail_shift_mm,
                        0.0..=90.0,
                        t,
                    );
                });
            }
        });

        white_card(ui, t, |ui| {
            ui.label(RichText::new("ВЫСОТЫ Z И СКОРОСТИ").size(11.0).strong().color(t.muted));
            ui.columns(3, |cols| {
                changed |= compact_num(
                    &mut cols[0],
                    "Z письма",
                    &mut self.state.cfg.z_draw,
                    0.0..=25.0,
                    t,
                );
                changed |= compact_num(
                    &mut cols[1],
                    "Z переезда",
                    &mut self.state.cfg.z_travel,
                    2.0..=35.0,
                    t,
                );
                changed |= compact_num(
                    &mut cols[2],
                    "DRY +Z",
                    &mut self.state.cfg.z_safe_extra,
                    0.0..=40.0,
                    t,
                );
            });
            ui.columns(3, |cols| {
                changed |= compact_num(
                    &mut cols[0],
                    "F письма",
                    &mut self.state.cfg.speed_draw,
                    400.0..=4500.0,
                    t,
                );
                changed |= compact_num(
                    &mut cols[1],
                    "F переезд",
                    &mut self.state.cfg.speed_travel,
                    1500.0..=12000.0,
                    t,
                );
                changed |= compact_num(
                    &mut cols[2],
                    "F оси Z",
                    &mut self.state.cfg.speed_z,
                    300.0..=2400.0,
                    t,
                );
            });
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

        white_card(ui, t, |ui| {
            ui.label(
                RichText::new("ШАБЛОН «ТЕСТОВЫЙ ТЕКСТ»")
                    .size(11.0)
                    .strong()
                    .color(t.muted),
            );
            ui.add_space(4.0);
            if ui
                .add(
                    egui::TextEdit::multiline(&mut self.state.sample_text)
                        .desired_rows(5)
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                changed = true;
            }
        });

        if changed {
            self.mark_dirty(now);
        }
    }
}
