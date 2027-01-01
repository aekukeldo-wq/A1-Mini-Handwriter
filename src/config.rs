use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

pub const DEFAULT_SAMPLE_TEXT: &str = "\
Домашняя работа
Задание 1.
Привет! Это тестовый прогон
на Bambu Lab A1 mini в тетрадке.
2 + 2 * 2 = 6
Проверка: ё, й, ж, щ, ф, д, у.";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GridType {
    Cell,
    Lined,
    Blank,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaperPreset {
    Cell10,
    Cell6,
    Lined8,
    A5,
    Sq180,
    Custom,
}

impl PaperPreset {
    pub fn label(&self) -> &'static str {
        match self {
            PaperPreset::Cell10 => "Тетрадь клетка 5×5 (через клетку, 10 мм)",
            PaperPreset::Cell6 => "Тетрадь клетка 5×5 (в каждую, 6 мм)",
            PaperPreset::Lined8 => "Тетрадь линейка 8 мм (165×205)",
            PaperPreset::A5 => "Лист A5 (148×210)",
            PaperPreset::Sq180 => "Поле A1 mini (180×180)",
            PaperPreset::Custom => "Свой формат",
        }
    }

    pub fn all() -> &'static [PaperPreset] {
        &[
            PaperPreset::Cell10,
            PaperPreset::Cell6,
            PaperPreset::Lined8,
            PaperPreset::A5,
            PaperPreset::Sq180,
        ]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub bed_w: f32,
    pub bed_h: f32,
    pub paper_preset: PaperPreset,
    pub paper_w: f32,
    pub paper_h: f32,
    pub grid_type: GridType,
    pub grid_step_mm: f32,
    pub margin_left: f32,
    pub margin_right: f32,
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub paper_origin_x: f32,
    pub paper_origin_y: f32,
    pub pen_offset_x: f32,
    pub pen_offset_y: f32,
    pub z_draw: f32,
    pub z_travel: f32,
    pub z_safe_extra: f32,
    pub speed_draw: f32,
    pub speed_travel: f32,
    pub speed_z: f32,
    pub font_height_mm: f32,
    pub line_spacing_mm: f32,
    pub letter_spacing: f32,
    pub word_spacing: f32,
    pub slant_deg: f32,
    pub jitter_xy_mm: f32,
    pub jitter_scale_pct: f32,
    pub baseline_wave_mm: f32,
    pub word_space_jitter: f32,
    pub random_seed: u32,
    pub split_enabled: bool,
    pub split_y_mm: f32,
    pub rail_shift_mm: f32,
    pub dry_run: bool,
    pub emit_home_xy: bool,
    pub disable_heaters: bool,
    pub disable_runout: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            bed_w: 180.0,
            bed_h: 180.0,
            paper_preset: PaperPreset::Cell10,
            paper_w: 165.0,
            paper_h: 205.0,
            grid_type: GridType::Cell,
            grid_step_mm: 5.0,
            margin_left: 12.0,
            margin_right: 22.0,
            margin_top: 15.0,
            margin_bottom: 12.0,
            paper_origin_x: 7.5,
            paper_origin_y: -25.0,
            pen_offset_x: 0.0,
            pen_offset_y: 0.0,
            z_draw: 8.0,
            z_travel: 12.0,
            z_safe_extra: 15.0,
            speed_draw: 1800.0,
            speed_travel: 6000.0,
            speed_z: 900.0,
            font_height_mm: 3.8,
            line_spacing_mm: 10.0,
            letter_spacing: 1.22,
            word_spacing: 0.72,
            slant_deg: 6.0,
            jitter_xy_mm: 0.12,
            jitter_scale_pct: 3.0,
            baseline_wave_mm: 0.15,
            word_space_jitter: 0.12,
            random_seed: 42,
            split_enabled: true,
            split_y_mm: 160.0,
            rail_shift_mm: 45.0,
            dry_run: true,
            emit_home_xy: false,
            disable_heaters: true,
            disable_runout: true,
        }
    }
}

impl AppConfig {
    pub fn apply_preset(&mut self, preset: PaperPreset) {
        self.paper_preset = preset.clone();
        match preset {
            PaperPreset::Cell10 => {
                self.paper_w = 165.0;
                self.paper_h = 205.0;
                self.grid_type = GridType::Cell;
                self.grid_step_mm = 5.0;
                self.line_spacing_mm = 10.0;
                self.font_height_mm = 3.8;
                self.margin_left = 12.0;
                self.margin_right = 22.0;
            }
            PaperPreset::Cell6 => {
                self.paper_w = 165.0;
                self.paper_h = 205.0;
                self.grid_type = GridType::Cell;
                self.grid_step_mm = 5.0;
                self.line_spacing_mm = 6.0;
                self.font_height_mm = 3.2;
                self.margin_left = 12.0;
                self.margin_right = 22.0;
            }
            PaperPreset::Lined8 => {
                self.paper_w = 165.0;
                self.paper_h = 205.0;
                self.grid_type = GridType::Lined;
                self.grid_step_mm = 8.0;
                self.line_spacing_mm = 8.0;
                self.font_height_mm = 4.5;
                self.margin_left = 12.0;
                self.margin_right = 22.0;
            }
            PaperPreset::A5 => {
                self.paper_w = 148.0;
                self.paper_h = 210.0;
                self.grid_type = GridType::Blank;
                self.grid_step_mm = 5.0;
                self.line_spacing_mm = 8.0;
                self.font_height_mm = 4.4;
                self.margin_left = 12.0;
                self.margin_right = 12.0;
            }
            PaperPreset::Sq180 => {
                self.paper_w = 180.0;
                self.paper_h = 180.0;
                self.grid_type = GridType::Cell;
                self.grid_step_mm = 5.0;
                self.line_spacing_mm = 8.0;
                self.font_height_mm = 4.0;
                self.margin_left = 10.0;
                self.margin_right = 10.0;
            }
            PaperPreset::Custom => {}
        }
        self.align_back_center();
    }

    pub fn align_back_center(&mut self) {
        self.paper_origin_x = (self.bed_w - self.paper_w) * 0.5;
        self.paper_origin_y = self.bed_h - self.paper_h;
    }

    pub fn align_center(&mut self) {
        self.paper_origin_x = (self.bed_w - self.paper_w) * 0.5;
        self.paper_origin_y = (self.bed_h - self.paper_h) * 0.5;
    }

    pub fn align_origin(&mut self) {
        self.paper_origin_x = 0.0;
        self.paper_origin_y = 0.0;
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedState {
    pub cfg: AppConfig,
    pub text: String,
    pub sample_text: String,
    pub dark_theme: bool,
}

impl Default for SavedState {
    fn default() -> Self {
        Self {
            cfg: AppConfig::default(),
            text: DEFAULT_SAMPLE_TEXT.to_string(),
            sample_text: DEFAULT_SAMPLE_TEXT.to_string(),
            dark_theme: false,
        }
    }
}

pub fn data_dir() -> PathBuf {
    if let Some(proj) = directories::ProjectDirs::from("com", "A1Mini", "Handwriter") {
        let dir = proj.data_local_dir().to_path_buf();
        let _ = fs::create_dir_all(&dir);
        return dir;
    }
    let fallback = PathBuf::from(".");
    fallback
}

pub fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

pub fn glyphs_path() -> PathBuf {
    data_dir().join("custom_glyphs.json")
}

pub fn load_state() -> SavedState {
    let path = settings_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(parsed) = serde_json::from_str::<SavedState>(&raw) {
            return parsed;
        }
    }
    SavedState::default()
}

pub fn save_state(state: &SavedState) {
    let path = settings_path();
    if let Ok(json) = serde_json::to_string_pretty(state) {
        let _ = fs::write(path, json);
    }
}
