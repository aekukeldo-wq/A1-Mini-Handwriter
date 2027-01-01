use crate::config::glyphs_path;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub type Stroke = Vec<[f32; 2]>;
pub type GlyphVariant = Vec<Stroke>;

const DEFAULT_GLYPHS_JSON: &str = include_str!("../assets/default_glyphs.json");

#[derive(Clone, Debug)]
pub struct GlyphStore {
    pub defaults: BTreeMap<String, GlyphVariant>,
    pub custom: BTreeMap<String, Vec<GlyphVariant>>,
}

impl GlyphStore {
    pub fn load() -> Self {
        let defaults: BTreeMap<String, GlyphVariant> =
            serde_json::from_str(DEFAULT_GLYPHS_JSON).unwrap_or_default();
        let custom: BTreeMap<String, Vec<GlyphVariant>> = fs::read_to_string(glyphs_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Self { defaults, custom }
    }

    pub fn save_custom(&self) {
        if let Ok(json) = serde_json::to_string_pretty(&self.custom) {
            let _ = fs::write(glyphs_path(), json);
        }
    }

    pub fn export_json(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(&self.custom).map_err(|e| e.to_string())?;
        fs::write(path, json).map_err(|e| e.to_string())
    }

    pub fn import_json(&mut self, path: &Path) -> Result<usize, String> {
        let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
        let parsed: BTreeMap<String, Vec<GlyphVariant>> =
            serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        let mut count = 0usize;
        for (k, v) in parsed {
            if !v.is_empty() {
                self.custom.insert(k, v);
                count += 1;
            }
        }
        self.save_custom();
        Ok(count)
    }

    pub fn get_variants(&self, ch: char) -> Option<Vec<&GlyphVariant>> {
        let key = ch.to_string();
        if let Some(list) = self.custom.get(&key) {
            let non_empty: Vec<&GlyphVariant> = list.iter().filter(|g| !g.is_empty()).collect();
            if !non_empty.is_empty() {
                return Some(non_empty);
            }
        }
        if let Some(def) = self.defaults.get(&key) {
            return Some(vec![def]);
        }
        // Fallback for uppercase/lowercase Cyrillic or Latin
        for lc in ch.to_lowercase() {
            let k = lc.to_string();
            if let Some(def) = self.defaults.get(&k) {
                return Some(vec![def]);
            }
        }
        for uc in ch.to_uppercase() {
            let k = uc.to_string();
            if let Some(def) = self.defaults.get(&k) {
                return Some(vec![def]);
            }
        }
        None
    }

    pub fn ensure_custom_variant(&mut self, key: &str, variant_idx: usize) -> &mut GlyphVariant {
        let list = self.custom.entry(key.to_string()).or_insert_with(|| {
            if let Some(def) = self.defaults.get(key) {
                vec![def.clone()]
            } else {
                vec![Vec::new()]
            }
        });
        while list.len() <= variant_idx {
            list.push(Vec::new());
        }
        &mut list[variant_idx]
    }

    pub fn variant_count(&self, key: &str) -> usize {
        self.custom.get(key).map(|v| v.len()).unwrap_or(1).max(1)
    }

    pub fn has_custom(&self, key: &str) -> bool {
        self.custom
            .get(key)
            .map(|v| v.iter().any(|g| !g.is_empty()))
            .unwrap_or(false)
    }

    pub fn all_palette_chars() -> Vec<char> {
        let s = "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдеёжзийклмнопрстуфхцчшщъыьэюя0123456789.,!?:;-—–+*×÷=/()«»\"№%•";
        s.chars().collect()
    }
}

pub fn glyph_width(g: &GlyphVariant) -> f32 {
    let mut max_x = 0.0f32;
    let mut min_x = f32::MAX;
    for stroke in g {
        for p in stroke {
            if p[0] < min_x {
                min_x = p[0];
            }
            if p[0] > max_x {
                max_x = p[0];
            }
        }
    }
    if min_x == f32::MAX {
        0.35
    } else {
        (max_x - min_x.min(0.0)).max(0.20)
    }
}
