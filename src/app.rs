use crate::config::{load_state, save_state, GridType, PaperPreset, SavedState};
use crate::gcode::{
    build_calibration_box, build_gcode, filter_strokes, generate_strokes, validate_bed, BedStroke,
    ViewMode,
};
use crate::glyphs::GlyphStore;
use egui::{
    Color32, FontId, Pos2, Rect, Rounding, Sense, Stroke, Ui, Vec2,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum SidebarTab {
    Text,
    Paper,
    Font,
    Printer,
    Glyphs,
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
        apply_theme(&cc.egui_ctx, state.dark_theme);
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
                    format!("Сохранено: {}", path.file_name().unwrap_or_default().to_string_lossy()),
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

fn apply_theme(ctx: &egui::Context, dark: bool) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.window_rounding = Rounding::same(10.0);
    visuals.widgets.noninteractive.rounding = Rounding::same(6.0);
    visuals.widgets.inactive.rounding = Rounding::same(6.0);
    visuals.widgets.hovered.rounding = Rounding::same(6.0);
    visuals.widgets.active.rounding = Rounding::same(6.0);
    ctx.set_visuals(visuals);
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
        let accent = Color32::from_rgb(16, 185, 129); // emerald #10b981
        let cyan = Color32::from_rgb(14, 165, 233); // cyan #0ea5e9
        let warn_orange = Color32::from_rgb(245, 158, 11);
        let err_red = Color32::from_rgb(239, 68, 68);

        // Top header bar
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.heading("A1 Mini Handwriter v4.0");
                ui.label(
                    egui::RichText::new("Rust Native")
                        .small()
                        .color(accent),
                );
                ui.separator();

                let badge_color = if validation.ok { accent } else { err_red };
                ui.colored_label(badge_color, &validation.message);

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let theme_btn = if self.state.dark_theme {
                        "☀ Светлая"
                    } else {
                        "🌙 Тёмная"
                    };
                    if ui.button(theme_btn).clicked() {
                        self.state.dark_theme = !self.state.dark_theme;
                        apply_theme(ctx, self.state.dark_theme);
                        self.mark_dirty(now);
                    }
                    if ui.button("P2 G-code").clicked() {
                        self.save_gcode_dialog(Some(2), now);
                    }
                    if ui.button("P1 G-code").clicked() {
                        self.save_gcode_dialog(Some(1), now);
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("⬇ Весь G-code")
                                    .color(Color32::WHITE)
                                    .strong(),
                            )
                            .fill(accent),
                        )
                        .clicked()
                    {
                        self.save_gcode_dialog(None, now);
                    }
                });
            });
            ui.add_space(4.0);
        });

        // Bottom status/toast bar
        if let Some((msg, expire)) = &self.toast {
            if now < *expire {
                egui::TopBottomPanel::bottom("toast_bar").show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.colored_label(accent, msg);
                    });
                });
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            } else {
                self.toast = None;
            }
        }

        // Left sidebar
        egui::SidePanel::left("sidebar")
            .resizable(true)
            .default_width(370.0)
            .min_width(300.0)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.tab, SidebarTab::Text, "Текст");
                    ui.selectable_value(&mut self.tab, SidebarTab::Paper, "Лист");
                    ui.selectable_value(&mut self.tab, SidebarTab::Font, "Почерк");
                    ui.selectable_value(&mut self.tab, SidebarTab::Printer, "Принтер");
                    ui.selectable_value(&mut self.tab, SidebarTab::Glyphs, "Буквы");
                });
                ui.separator();

                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    SidebarTab::Text => self.ui_tab_text(ui, now),
                    SidebarTab::Paper => self.ui_tab_paper(ui, now),
                    SidebarTab::Font => self.ui_tab_font(ui, now),
                    SidebarTab::Printer => self.ui_tab_printer(ui, now),
                    SidebarTab::Glyphs => self.ui_tab_glyphs(ui, now, accent),
                });
            });

        // Central interactive bed & paper preview
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Вид:");
                ui.selectable_value(&mut self.view_mode, ViewMode::All, "Весь лист");
                ui.selectable_value(&mut self.view_mode, ViewMode::Part1, "Часть 1 (верх)");
                ui.selectable_value(&mut self.view_mode, ViewMode::Part2, "Часть 2 (низ + сдвиг)");
                ui.separator();
                if ui.button("Сброс зума").clicked() {
                    self.zoom = 1.0;
                    self.pan = Vec2::ZERO;
                }
                ui.label(
                    egui::RichText::new(format!("Штрихов: {}", validation.stroke_count))
                        .small(),
                );
            });
            ui.add_space(4.0);

            let (rect, response) =
                ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
            let painter = ui.painter_at(rect);

            // Background
            let bg = if self.state.dark_theme {
                Color32::from_rgb(15, 23, 42)
            } else {
                Color32::from_rgb(241, 245, 249)
            };
            painter.rect_filled(rect, 8.0, bg);

            // Zoom & pan input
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
            let base_scale = ((rect.width() - 60.0) / cfg.bed_w)
                .min((rect.height() - 60.0) / cfg.bed_h)
                .max(0.5);
            let scale = base_scale * self.zoom;
            let center = rect.center() + self.pan;

            let bed_to_screen = |bx: f32, by: f32| -> Pos2 {
                Pos2::new(
                    center.x + (bx - cfg.bed_w * 0.5) * scale,
                    center.y - (by - cfg.bed_h * 0.5) * scale,
                )
            };

            // A1 mini bed rectangle (0..180, 0..180)
            let bed_tl = bed_to_screen(0.0, cfg.bed_h);
            let bed_br = bed_to_screen(cfg.bed_w, 0.0);
            let bed_rect = Rect::from_two_pos(bed_tl, bed_br);
            let bed_fill = if self.state.dark_theme {
                Color32::from_rgb(30, 41, 59)
            } else {
                Color32::from_rgb(226, 232, 240)
            };
            painter.rect_filled(bed_rect, 4.0, bed_fill);
            painter.rect_stroke(bed_rect, 4.0, Stroke::new(1.5_f32, Color32::from_rgb(100, 116, 139)));

            // Paper rectangle
            let p_tl = bed_to_screen(cfg.paper_origin_x, cfg.paper_origin_y + cfg.paper_h);
            let p_br = bed_to_screen(cfg.paper_origin_x + cfg.paper_w, cfg.paper_origin_y);
            let paper_rect = Rect::from_two_pos(p_tl, p_br);
            painter.rect_filled(paper_rect, 1.0, Color32::from_rgb(252, 252, 248));
            painter.rect_stroke(
                paper_rect,
                1.0,
                Stroke::new(1.2_f32, Color32::from_rgb(148, 163, 184)),
            );

            // Notebook grid (cell or lined)
            let grid_col = Color32::from_rgb(203, 213, 225);
            let step = cfg.grid_step_mm.max(2.0);
            match cfg.grid_type {
                GridType::Cell => {
                    let mut x = step;
                    while x < cfg.paper_w {
                        let a = bed_to_screen(cfg.paper_origin_x + x, cfg.paper_origin_y);
                        let b = bed_to_screen(
                            cfg.paper_origin_x + x,
                            cfg.paper_origin_y + cfg.paper_h,
                        );
                        painter.line_segment([a, b], Stroke::new(0.6_f32, grid_col));
                        x += step;
                    }
                    let mut y = step;
                    while y < cfg.paper_h {
                        let a = bed_to_screen(cfg.paper_origin_x, cfg.paper_origin_y + y);
                        let b = bed_to_screen(
                            cfg.paper_origin_x + cfg.paper_w,
                            cfg.paper_origin_y + y,
                        );
                        painter.line_segment([a, b], Stroke::new(0.6_f32, grid_col));
                        y += step;
                    }
                }
                GridType::Lined => {
                    let mut y = step;
                    while y < cfg.paper_h {
                        let a = bed_to_screen(cfg.paper_origin_x, cfg.paper_origin_y + y);
                        let b = bed_to_screen(
                            cfg.paper_origin_x + cfg.paper_w,
                            cfg.paper_origin_y + y,
                        );
                        painter.line_segment([a, b], Stroke::new(0.7_f32, grid_col));
                        y += step;
                    }
                }
                GridType::Blank => {}
            }

            // Pen-reach zone (bed shifted by pen_offset)
            let reach_tl = bed_to_screen(cfg.pen_offset_x, cfg.bed_h + cfg.pen_offset_y);
            let reach_br = bed_to_screen(cfg.bed_w + cfg.pen_offset_x, cfg.pen_offset_y);
            let reach_rect = Rect::from_two_pos(reach_tl, reach_br);
            draw_dashed_rect(&painter, reach_rect, Stroke::new(1.5_f32, warn_orange), 7.0, 5.0);

            // Split line
            if cfg.split_enabled {
                let sy = cfg.bed_h - cfg.split_y_mm;
                let a = bed_to_screen(0.0, sy);
                let b = bed_to_screen(cfg.bed_w, sy);
                painter.line_segment([a, b], Stroke::new(1.2_f32, cyan));
            }

            // Render strokes
            let ink_p1 = Color32::from_rgb(29, 78, 216); // blue ballpoint pen
            let ink_p2 = Color32::from_rgb(13, 148, 136); // teal for shifted part 2
            for s in filter_strokes(&self.cached_strokes, self.view_mode) {
                let col = if s.part == 1 { ink_p1 } else { ink_p2 };
                let pen_stroke = Stroke::new((1.1 * self.zoom.sqrt()).max(0.8), col);
                for win in s.points.windows(2) {
                    let a = bed_to_screen(win[0][0], win[0][1]);
                    let b = bed_to_screen(win[1][0], win[1][1]);
                    painter.line_segment([a, b], pen_stroke);
                }
            }

            // Bed corner label (0,0)
            painter.text(
                bed_to_screen(2.0, 2.0),
                egui::Align2::LEFT_BOTTOM,
                "(0, 0)",
                FontId::proportional(11.0),
                Color32::from_rgb(148, 163, 184),
            );
            painter.text(
                bed_to_screen(cfg.bed_w - 2.0, cfg.bed_h - 2.0),
                egui::Align2::RIGHT_TOP,
                format!("Стол {:.0}×{:.0} мм", cfg.bed_w, cfg.bed_h),
                FontId::proportional(11.0),
                Color32::from_rgb(148, 163, 184),
            );
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        save_state(&self.state);
    }
}

impl HandwriterApp {
    fn ui_tab_text(&mut self, ui: &mut Ui, now: f64) {
        ui.label("Текст домашки (автосохранение):");
        let resp = ui.add(
            egui::TextEdit::multiline(&mut self.state.text)
                .desired_rows(12)
                .desired_width(f32::INFINITY),
        );
        if resp.changed() {
            self.mark_dirty(now);
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button("Вставить тестовый текст").clicked() {
                self.state.text = self.state.sample_text.clone();
                self.mark_dirty(now);
                self.show_toast("Вставлен шаблон тестового текста", now);
            }
            if ui.button("Очистить").clicked() {
                self.state.text.clear();
                self.mark_dirty(now);
            }
        });
        ui.add_space(10.0);
        ui.separator();
        ui.label("Шаблон «Тестовый текст» (можно менять):");
        let sresp = ui.add(
            egui::TextEdit::multiline(&mut self.state.sample_text)
                .desired_rows(5)
                .desired_width(f32::INFINITY),
        );
        if sresp.changed() {
            self.mark_dirty(now);
        }
    }

    fn ui_tab_paper(&mut self, ui: &mut Ui, now: f64) {
        let mut changed = false;
        ui.label("Формат листа:");
        egui::ComboBox::from_id_salt("preset_combo")
            .selected_text(self.state.cfg.paper_preset.label())
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for p in PaperPreset::all() {
                    if ui
                        .selectable_value(&mut self.state.cfg.paper_preset, p.clone(), p.label())
                        .clicked()
                    {
                        self.state.cfg.apply_preset(p.clone());
                        changed = true;
                    }
                }
            });

        ui.add_space(6.0);
        ui.label("Размеры и сетка (мм):");
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.paper_w, 80.0..=220.0).text("Ширина листа"))
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.paper_h, 80.0..=250.0).text("Высота листа"))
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

        ui.separator();
        ui.label("Поля (мм):");
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.margin_left, 0.0..=40.0).text("Слева"))
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.margin_right, 0.0..=40.0).text("Справа"))
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.margin_top, 0.0..=40.0).text("Сверху"))
            .changed();

        ui.separator();
        ui.label("Позиция листа на столе A1 mini (мм):");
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

        ui.separator();
        changed |= ui
            .checkbox(
                &mut self.state.cfg.split_enabled,
                "Делить высокий лист на P1 и P2",
            )
            .changed();
        if self.state.cfg.split_enabled {
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.split_y_mm, 80.0..=180.0).text("Зона P1 (мм)"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut self.state.cfg.rail_shift_mm, 0.0..=90.0).text("Сдвиг P2 (мм)"))
                .changed();
        }

        if changed {
            self.mark_dirty(now);
        }
    }

    fn ui_tab_font(&mut self, ui: &mut Ui, now: f64) {
        let mut changed = false;
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.font_height_mm, 2.0..=9.0).text("Высота букв (мм)"))
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.line_spacing_mm, 4.0..=18.0).text("Между строками"))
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

        ui.separator();
        ui.label("Очеловечивание (живой почерк):");
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.jitter_xy_mm, 0.0..=0.5).text("Дрожь XY (мм)"))
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.jitter_scale_pct, 0.0..=12.0).text("Разброс размера (%)"))
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.baseline_wave_mm, 0.0..=0.6).text("Волна строки (мм)"))
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.word_space_jitter, 0.0..=0.4).text("Разброс пробелов"))
            .changed();
        ui.horizontal(|ui| {
            ui.label("Seed:");
            changed |= ui
                .add(egui::DragValue::new(&mut self.state.cfg.random_seed))
                .changed();
            if ui.button("Новый seed").clicked() {
                self.state.cfg.random_seed = self.state.cfg.random_seed.wrapping_add(137);
                changed = true;
            }
        });

        if changed {
            self.mark_dirty(now);
        }
    }

    fn ui_tab_printer(&mut self, ui: &mut Ui, now: f64) {
        let mut changed = false;
        changed |= ui
            .checkbox(
                &mut self.state.cfg.dry_run,
                "DRY RUN (безопасный прогон над листом)",
            )
            .changed();
        ui.separator();
        ui.label("Смещение держателя ручки (pen offset, мм):");
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.pen_offset_x, -50.0..=50.0).text("Offset X"))
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.pen_offset_y, -50.0..=50.0).text("Offset Y"))
            .changed();

        ui.separator();
        ui.label("Высоты Z (мм):");
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.z_draw, 0.0..=25.0).text("Z письма"))
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.z_travel, 2.0..=35.0).text("Z переезда"))
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.z_safe_extra, 0.0..=40.0).text("DRY RUN +Z"))
            .changed();

        ui.separator();
        ui.label("Скорости (мм/мин):");
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.speed_draw, 400.0..=4500.0).text("Письмо"))
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.speed_travel, 1500.0..=12000.0).text("Переезд"))
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut self.state.cfg.speed_z, 300.0..=2400.0).text("Ось Z"))
            .changed();

        ui.separator();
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

        ui.add_space(6.0);
        if ui.button("📐 Скачать калибровочный квадрат 20×20 мм").clicked() {
            self.save_calibration_dialog(now);
        }

        if changed {
            self.mark_dirty(now);
        }
    }

    fn ui_tab_glyphs(&mut self, ui: &mut Ui, now: f64, accent: Color32) {
        ui.label("Выбери букву и нарисуй свой штрих мышкой:");
        ui.horizontal_wrapped(|ui| {
            for ch in GlyphStore::all_palette_chars() {
                let key = ch.to_string();
                let is_sel = ch == self.selected_char;
                let has_c = self.glyphs.has_custom(&key);
                let txt = if has_c {
                    egui::RichText::new(key).color(accent).strong()
                } else {
                    egui::RichText::new(key)
                };
                if ui.selectable_label(is_sel, txt).clicked() {
                    self.selected_char = ch;
                    self.selected_variant = 0;
                    self.active_stroke.clear();
                }
            }
        });

        ui.separator();
        let key = self.selected_char.to_string();
        let total_vars = self.glyphs.variant_count(&key);
        ui.horizontal(|ui| {
            ui.label(format!("Символ: «{}» (вариант {}/{})", key, self.selected_variant + 1, total_vars));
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

        // Drawing canvas
        let side = ui.available_width().min(260.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(side), Sense::drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 6.0, Color32::from_rgb(252, 252, 248));
        painter.rect_stroke(rect, 6.0, Stroke::new(1.0_f32, Color32::GRAY));

        // Baseline & x-height guides
        let to_screen = |gx: f32, gy: f32| -> Pos2 {
            Pos2::new(
                rect.left() + (gx + 0.1) * (rect.width() / 0.9),
                rect.bottom() - (gy + 0.25) * (rect.height() / 1.45),
            )
        };
        let to_glyph = |p: Pos2| -> [f32; 2] {
            let gx = (p.x - rect.left()) / (rect.width() / 0.9) - 0.1;
            let gy = (rect.bottom() - p.y) / (rect.height() / 1.45) - 0.25;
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

        // Draw existing glyph strokes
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

        // Mouse stroke input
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
                    Some(last) => ((g[0] - last[0]).powi(2) + (g[1] - last[1]).powi(2)).sqrt() > 0.015,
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
                let gv = self.glyphs.ensure_custom_variant(&key, self.selected_variant);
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
                Stroke::new(2.5_f32, accent),
            );
        }

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button("Очистить букву").clicked() {
                let gv = self.glyphs.ensure_custom_variant(&key, self.selected_variant);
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
            if ui.button("Экспорт почерка (.json)").clicked() {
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
            if ui.button("Импорт (.json)").clicked() {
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
    }
}
