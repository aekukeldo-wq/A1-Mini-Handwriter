use crate::config::AppConfig;
use crate::glyphs::{glyph_width, GlyphStore};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    All,
    Part1,
    Part2,
}

#[derive(Clone, Debug)]
pub struct BedStroke {
    pub points: Vec<[f32; 2]>,
    pub part: u8, // 1 = top/main, 2 = bottom after rail shift
}

#[derive(Clone, Debug)]
pub struct BedValidation {
    pub ok: bool,
    pub message: String,
    pub min_x: f32,
    pub max_x: f32,
    pub min_y: f32,
    pub max_y: f32,
    pub stroke_count: usize,
}

struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Self {
        Self(if seed == 0 { 0x9E37_79B9 } else { seed })
    }
    fn next_f32(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32) / (u32::MAX as f32)
    }
    fn signed(&mut self) -> f32 {
        self.next_f32() * 2.0 - 1.0
    }
}

pub fn generate_strokes(text: &str, cfg: &AppConfig, glyphs: &GlyphStore) -> Vec<BedStroke> {
    let mut out = Vec::new();
    let mut rng = Rng::new(cfg.random_seed);

    let start_x = cfg.margin_left;
    let max_line_x = (cfg.paper_w - cfg.margin_right).max(start_x + 10.0);
    let fh = cfg.font_height_mm.max(1.0);
    let line_step = cfg.line_spacing_mm.max(fh * 1.15);
    let slant_k = (cfg.slant_deg.to_radians()).tan();

    // Baseline in paper coordinates (Y=0 at bottom of sheet, Y=paper_h at top)
    let mut y_paper_base = cfg.paper_h - cfg.margin_top - fh;

    for raw_line in text.lines() {
        let mut x = start_x;
        let phase = rng.next_f32() * std::f32::consts::TAU;
        let words: Vec<&str> = raw_line.split(' ').collect();

        for (wi, word) in words.iter().enumerate() {
            if wi > 0 {
                let ws = fh * cfg.word_spacing * (1.0 + rng.signed() * cfg.word_space_jitter);
                x += ws.max(fh * 0.25);
            }

            // Estimate word width for wrapping
            let mut w_est = 0.0f32;
            for ch in word.chars() {
                if let Some(vars) = glyphs.get_variants(ch) {
                    w_est += glyph_width(vars[0]) * fh * cfg.letter_spacing;
                } else {
                    w_est += fh * 0.45;
                }
            }
            if x > start_x && x + w_est > max_line_x {
                x = start_x;
                y_paper_base -= line_step;
            }

            for ch in word.chars() {
                let Some(vars) = glyphs.get_variants(ch) else {
                    x += fh * 0.45;
                    continue;
                };
                let pick = ((rng.next_f32() * vars.len() as f32).floor() as usize)
                    .min(vars.len() - 1);
                let g = vars[pick];
                let scale_j = 1.0 + rng.signed() * (cfg.jitter_scale_pct / 100.0);
                let gh = fh * scale_j;
                let char_dx = rng.signed() * cfg.jitter_xy_mm;
                let char_dy = rng.signed() * cfg.jitter_xy_mm;
                let wave = ((x * 0.08 + phase).sin()) * cfg.baseline_wave_mm;

                let base_y_paper = y_paper_base + wave + char_dy;

                // Determine part by paper Y -> bed Y before shift
                let bed_y_unshifted = cfg.paper_origin_y + base_y_paper;
                let is_part2 = cfg.split_enabled && bed_y_unshifted < (cfg.bed_h - cfg.split_y_mm);
                let part = if is_part2 { 2 } else { 1 };
                let shift_y = if is_part2 { cfg.rail_shift_mm } else { 0.0 };

                for stroke in g {
                    if stroke.len() < 2 {
                        continue;
                    }
                    let mut pts = Vec::with_capacity(stroke.len());
                    for p in stroke {
                        let lx = p[0] * gh + p[1] * gh * slant_k + rng.signed() * (cfg.jitter_xy_mm * 0.35);
                        let ly = p[1] * gh + rng.signed() * (cfg.jitter_xy_mm * 0.35);
                        let px = x + char_dx + lx;
                        let py = base_y_paper + ly;
                        let bx = cfg.paper_origin_x + px + cfg.pen_offset_x;
                        let by = cfg.paper_origin_y + py + cfg.pen_offset_y + shift_y;
                        pts.push([bx, by]);
                    }
                    out.push(BedStroke { points: pts, part });
                }

                x += glyph_width(g) * gh * cfg.letter_spacing;
            }
        }

        y_paper_base -= line_step;
    }

    out
}

pub fn filter_strokes(strokes: &[BedStroke], view: ViewMode) -> Vec<&BedStroke> {
    strokes
        .iter()
        .filter(|s| match view {
            ViewMode::All => true,
            ViewMode::Part1 => s.part == 1,
            ViewMode::Part2 => s.part == 2,
        })
        .collect()
}

pub fn validate_bed(strokes: &[BedStroke], cfg: &AppConfig, view: ViewMode) -> BedValidation {
    let subset = filter_strokes(strokes, view);
    if subset.is_empty() {
        return BedValidation {
            ok: true,
            message: "Нет штрихов для выбранной части".to_string(),
            min_x: 0.0,
            max_x: 0.0,
            min_y: 0.0,
            max_y: 0.0,
            stroke_count: 0,
        };
    }

    let check_part = |part_filter: Option<u8>| -> (f32, f32, f32, f32, Vec<String>) {
        let mut min_x = f32::MAX;
        let mut max_x = f32::MIN;
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        for s in strokes {
            if let Some(p) = part_filter {
                if s.part != p {
                    continue;
                }
            }
            for pt in &s.points {
                min_x = min_x.min(pt[0]);
                max_x = max_x.max(pt[0]);
                min_y = min_y.min(pt[1]);
                max_y = max_y.max(pt[1]);
            }
        }
        let mut errs = Vec::new();
        if min_x < 0.0 {
            errs.push(format!("X < 0 ({:.1} мм)", min_x));
        }
        if max_x > cfg.bed_w {
            errs.push(format!("X > {:.0} ({:.1} мм)", cfg.bed_w, max_x));
        }
        if min_y < 0.0 {
            errs.push(format!("Y < 0 ({:.1} мм)", min_y));
        }
        if max_y > cfg.bed_h {
            errs.push(format!("Y > {:.0} ({:.1} мм)", cfg.bed_h, max_y));
        }
        (min_x, max_x, min_y, max_y, errs)
    };

    match view {
        ViewMode::All => {
            let (min_x1, max_x1, min_y1, max_y1, e1) = check_part(Some(1));
            let has_p2 = strokes.iter().any(|s| s.part == 2);
            let (min_x2, max_x2, min_y2, max_y2, e2) = if has_p2 {
                check_part(Some(2))
            } else {
                (min_x1, max_x1, min_y1, max_y1, Vec::new())
            };
            let min_x = min_x1.min(min_x2);
            let max_x = max_x1.max(max_x2);
            let min_y = min_y1.min(min_y2);
            let max_y = max_y1.max(max_y2);

            let mut parts_msg = Vec::new();
            if !e1.is_empty() {
                parts_msg.push(format!("P1: {}", e1.join(", ")));
            }
            if has_p2 && !e2.is_empty() {
                parts_msg.push(format!("P2: {}", e2.join(", ")));
            }
            if parts_msg.is_empty() {
                BedValidation {
                    ok: true,
                    message: format!("В столе {:.0}×{:.0} мм (всё ОК)", cfg.bed_w, cfg.bed_h),
                    min_x,
                    max_x,
                    min_y,
                    max_y,
                    stroke_count: subset.len(),
                }
            } else {
                BedValidation {
                    ok: false,
                    message: format!("Выход за стол! {}", parts_msg.join(" | ")),
                    min_x,
                    max_x,
                    min_y,
                    max_y,
                    stroke_count: subset.len(),
                }
            }
        }
        ViewMode::Part1 | ViewMode::Part2 => {
            let p = if view == ViewMode::Part1 { 1 } else { 2 };
            let (min_x, max_x, min_y, max_y, errs) = check_part(Some(p));
            if errs.is_empty() {
                BedValidation {
                    ok: true,
                    message: format!("P{}: в столе {:.0}×{:.0} мм", p, cfg.bed_w, cfg.bed_h),
                    min_x,
                    max_x,
                    min_y,
                    max_y,
                    stroke_count: subset.len(),
                }
            } else {
                BedValidation {
                    ok: false,
                    message: format!("P{} выход за стол: {}", p, errs.join(", ")),
                    min_x,
                    max_x,
                    min_y,
                    max_y,
                    stroke_count: subset.len(),
                }
            }
        }
    }
}

pub fn build_gcode(strokes: &[&BedStroke], cfg: &AppConfig, title: &str) -> String {
    let z_down = if cfg.dry_run {
        cfg.z_draw + cfg.z_safe_extra
    } else {
        cfg.z_draw
    };
    let z_up = if cfg.dry_run {
        cfg.z_travel + cfg.z_safe_extra
    } else {
        cfg.z_travel
    };
    let z_safe = z_up + 5.0;

    let mut out = vec![
        format!("; A1 Mini Handwriter v4.0 (Rust Native) - {}", title),
        format!(
            "; Mode: {} | Z_draw={:.2} | Z_travel={:.2}",
            if cfg.dry_run { "DRY_RUN" } else { "DRAW" },
            z_down,
            z_up
        ),
        "G21".to_string(),
        "G90".to_string(),
    ];
    if cfg.disable_heaters {
        out.push("M104 S0".to_string());
        out.push("M140 S0".to_string());
        out.push("M106 S0".to_string());
    }
    if cfg.disable_runout {
        out.push("M412 S0".to_string());
    }
    if cfg.emit_home_xy {
        out.push("G28 X Y".to_string());
    }
    out.push(format!("G1 Z{:.2} F{:.0}", z_safe, cfg.speed_z));

    for s in strokes {
        if s.points.len() < 2 {
            continue;
        }
        let p0 = s.points[0];
        out.push(format!(
            "G0 X{:.2} Y{:.2} F{:.0}",
            p0[0], p0[1], cfg.speed_travel
        ));
        out.push(format!("G1 Z{:.2} F{:.0}", z_down, cfg.speed_z));
        for pt in &s.points[1..] {
            out.push(format!(
                "G1 X{:.2} Y{:.2} F{:.0}",
                pt[0], pt[1], cfg.speed_draw
            ));
        }
        out.push(format!("G1 Z{:.2} F{:.0}", z_up, cfg.speed_z));
    }

    out.push(format!("G1 Z{:.2} F{:.0}", z_safe, cfg.speed_z));
    out.push("G0 X10.00 Y170.00 F6000".to_string());
    out.push("M400".to_string());
    out.push("; End of job".to_string());
    out.join("\n") + "\n"
}

pub fn build_calibration_box(cfg: &AppConfig) -> String {
    let x0 = (cfg.bed_w * 0.5 - 10.0 + cfg.pen_offset_x).clamp(2.0, cfg.bed_w - 22.0);
    let y0 = (cfg.bed_h * 0.5 - 10.0 + cfg.pen_offset_y).clamp(2.0, cfg.bed_h - 22.0);
    let cal = BedStroke {
        points: vec![
            [x0, y0],
            [x0 + 20.0, y0],
            [x0 + 20.0, y0 + 20.0],
            [x0, y0 + 20.0],
            [x0, y0],
        ],
        part: 1,
    };
    build_gcode(&[&cal], cfg, "Calibration 20x20mm (with pen offset)")
}


pub struct GcodeStats {
    pub draw_mm: f32,
    pub est_min: f32,
    pub p1_count: usize,
    pub p2_count: usize,
}

pub fn compute_stats(strokes: &[BedStroke], cfg: &AppConfig) -> GcodeStats {
    let mut draw_mm = 0.0f32;
    let mut travel_mm = 0.0f32;
    let mut p1_count = 0usize;
    let mut p2_count = 0usize;
    let mut prev: Option<[f32; 2]> = None;

    for s in strokes {
        if s.part == 1 {
            p1_count += 1;
        } else {
            p2_count += 1;
        }
        if let Some(p0) = s.points.first() {
            if let Some(pr) = prev {
                travel_mm += ((p0[0] - pr[0]).powi(2) + (p0[1] - pr[1]).powi(2)).sqrt();
            }
        }
        for w in s.points.windows(2) {
            draw_mm += ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt();
        }
        if let Some(last) = s.points.last() {
            prev = Some(*last);
        }
    }
    let sd = cfg.speed_draw.max(100.0);
    let st = cfg.speed_travel.max(100.0);
    let sz = cfg.speed_z.max(100.0);
    let z_lifts = strokes.len() as f32 * 2.0 * (cfg.z_travel - cfg.z_draw).abs();
    let est_min = draw_mm / sd + travel_mm / st + z_lifts / sz;
    GcodeStats {
        draw_mm,
        est_min,
        p1_count,
        p2_count,
    }
}
