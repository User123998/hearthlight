//! Cozy JSON UI theme loader & responsive display DPI scaler (`assets/ui/styles.json`).

use crate::lib::json::JsonValue;
use std::collections::HashMap;

#[derive(Copy, Clone, Debug)]
pub struct UiMetrics {
    pub ref_w: f32,
    pub ref_h: f32,
    pub min_scale: f32,
    pub max_scale: f32,
    pub border_width: f32,
    pub padding: f32,
    pub gap: f32,
    pub row_height: f32,
    pub slot_size: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct TypoStyle {
    pub size: f32,
    pub color: u32,
}

#[derive(Copy, Clone, Debug)]
pub struct BoxStyle {
    pub bg: u32,
    pub border: u32,
    pub accent: u32,
    pub border_width: f32,
    pub padding: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct ButtonStyle {
    pub bg: u32,
    pub hover: u32,
    pub pressed: u32,
    pub border: u32,
    pub text: u32,
    pub height: f32,
}

#[derive(Clone, Debug)]
pub struct UiTheme {
    pub metrics: UiMetrics,
    colors: HashMap<String, u32>,
    typography: HashMap<String, TypoStyle>,
    boxes: HashMap<String, BoxStyle>,
    buttons: HashMap<String, ButtonStyle>,
}

impl UiTheme {
    pub fn load_embedded() -> Self {
        let src = include_str!("../../assets/ui/styles.json");
        Self::from_json_str(src).expect("embedded assets/ui/styles.json must be valid")
    }

    pub fn from_json_str(src: &str) -> Result<Self, String> {
        let root = JsonValue::parse(src).map_err(|e| e.to_string())?;
        let m = root.get("metrics");
        let metrics = UiMetrics {
            ref_w: json_f32(m, "reference_width", 1280.0),
            ref_h: json_f32(m, "reference_height", 720.0),
            min_scale: json_f32(m, "min_scale", 0.72),
            max_scale: json_f32(m, "max_scale", 2.25),
            border_width: json_f32(m, "border_width", 2.0),
            padding: json_f32(m, "padding", 16.0),
            gap: json_f32(m, "gap", 10.0),
            row_height: json_f32(m, "row_height", 38.0),
            slot_size: json_f32(m, "slot_size", 46.0),
        };

        let mut colors = HashMap::new();
        if let Some(obj) = root.get("colors").and_then(|v| v.as_object()) {
            for (k, v) in obj {
                if let Some(hex) = v.as_str() {
                    if let Some(packed) = parse_hex_color(hex) {
                        colors.insert(k.clone(), packed);
                    }
                }
            }
        }

        let resolve = |tok: &str, fallback: u32| -> u32 {
            if tok.starts_with('#') {
                parse_hex_color(tok).unwrap_or(fallback)
            } else {
                colors.get(tok).copied().unwrap_or(fallback)
            }
        };

        let mut typography = HashMap::new();
        if let Some(obj) = root.get("typography").and_then(|v| v.as_object()) {
            for (k, v) in obj {
                let size = v.get("size").and_then(|n| n.as_f32()).unwrap_or(15.0);
                let col_tok = v.get("color").and_then(|n| n.as_str()).unwrap_or("text_primary");
                typography.insert(
                    k.clone(),
                    TypoStyle {
                        size,
                        color: resolve(col_tok, 0xFFDF_ECF5),
                    },
                );
            }
        }

        let mut boxes = HashMap::new();
        let mut buttons = HashMap::new();
        if let Some(obj) = root.get("styles").and_then(|v| v.as_object()) {
            for (k, v) in obj {
                if k.starts_with("button_") {
                    let bg = resolve(v.get("bg").and_then(|s| s.as_str()).unwrap_or("btn_secondary"), 0xFF38_2B21);
                    let hover = resolve(v.get("hover").and_then(|s| s.as_str()).unwrap_or("btn_secondary_hover"), bg);
                    let pressed = resolve(v.get("pressed").and_then(|s| s.as_str()).unwrap_or("btn_secondary_pressed"), bg);
                    let border = resolve(v.get("border").and_then(|s| s.as_str()).unwrap_or("border_wood"), 0xFF6B_5036);
                    let text = resolve(v.get("text").and_then(|s| s.as_str()).unwrap_or("text_primary"), 0xFFF5_EAD8);
                    let height = v.get("height").and_then(|n| n.as_f32()).unwrap_or(38.0);
                    buttons.insert(
                        k.clone(),
                        ButtonStyle { bg, hover, pressed, border, text, height },
                    );
                } else {
                    let bg = resolve(v.get("bg").and_then(|s| s.as_str()).unwrap_or("panel_bg"), 0xEC13_1921);
                    let border = resolve(v.get("border").and_then(|s| s.as_str()).unwrap_or("border_wood"), 0xFF36_506B);
                    let accent = resolve(v.get("accent").and_then(|s| s.as_str()).unwrap_or("border_brass"), border);
                    let bw = v.get("border_width").and_then(|n| n.as_f32()).unwrap_or(metrics.border_width);
                    let pad = v.get("padding").and_then(|n| n.as_f32()).unwrap_or(metrics.padding);
                    boxes.insert(
                        k.clone(),
                        BoxStyle {
                            bg,
                            border,
                            accent,
                            border_width: bw,
                            padding: pad,
                        },
                    );
                }
            }
        }

        Ok(Self {
            metrics,
            colors,
            typography,
            boxes,
            buttons,
        })
    }

    #[inline]
    pub fn compute_scale(&self, win_w: f32, win_h: f32, user_scale: f32) -> f32 {
        let sx = win_w / self.metrics.ref_w.max(1.0);
        let sy = win_h / self.metrics.ref_h.max(1.0);
        let auto = sx.min(sy).clamp(self.metrics.min_scale, self.metrics.max_scale);
        (auto * user_scale.clamp(0.7, 1.6)).clamp(0.65, 2.75)
    }

    #[inline]
    pub fn color(&self, key: &str, fallback: u32) -> u32 {
        self.colors.get(key).copied().unwrap_or(fallback)
    }

    #[inline]
    pub fn typo(&self, key: &str) -> TypoStyle {
        self.typography.get(key).copied().unwrap_or(TypoStyle {
            size: 15.0,
            color: self.color("text_primary", 0xFFD8_EAF5),
        })
    }

    #[inline]
    pub fn box_style(&self, key: &str) -> BoxStyle {
        self.boxes.get(key).copied().unwrap_or(BoxStyle {
            bg: self.color("panel_bg", 0xEC13_1921),
            border: self.color("border_wood", 0xFF36_506B),
            accent: self.color("border_brass", 0xFF4C_97C9),
            border_width: self.metrics.border_width,
            padding: self.metrics.padding,
        })
    }

    #[inline]
    pub fn button_style(&self, variant: &str) -> ButtonStyle {
        let full = format!("button_{variant}");
        self.buttons
            .get(&full)
            .or_else(|| self.buttons.get("button_secondary"))
            .copied()
            .unwrap_or(ButtonStyle {
                bg: 0xFF21_2B38,
                hover: 0xFF2C_3A4B,
                pressed: 0xFF18_202A,
                border: 0xFF36_506B,
                text: 0xFFD8_EAF5,
                height: 38.0,
            })
    }
}

#[inline]
fn json_f32(parent: Option<&JsonValue>, key: &str, fallback: f32) -> f32 {
    parent
        .and_then(|o| o.get(key))
        .and_then(|v| v.as_f32())
        .unwrap_or(fallback)
}

#[inline]
pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    ((a as u32) << 24) | ((b as u32) << 16) | ((g as u32) << 8) | (r as u32)
}

/// Parses `#RRGGBB` or `#RRGGBBAA` into packed Vulkan `VK_FORMAT_R8G8B8A8_UNORM` little-endian `u32`.
pub fn parse_hex_color(s: &str) -> Option<u32> {
    let hex = s.trim().strip_prefix('#')?;
    if hex.len() != 6 && hex.len() != 8 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    let a = if hex.len() == 8 {
        u8::from_str_radix(&hex[6..8], 16).ok()?
    } else {
        255
    };
    Some(rgba(r, g, b, a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_cozy_styles_json_and_scales_responsively() {
        let theme = UiTheme::load_embedded();
        assert_eq!(theme.button_style("primary").height as i32, 42);
        let s720 = theme.compute_scale(1280.0, 720.0, 1.0);
        let s1080 = theme.compute_scale(1920.0, 1080.0, 1.0);
        let s600 = theme.compute_scale(800.0, 600.0, 1.0);
        assert!((s720 - 1.0).abs() < 1e-4);
        assert!(s1080 > s720);
        assert!(s600 >= theme.metrics.min_scale && s600 < 1.0);
    }
}
