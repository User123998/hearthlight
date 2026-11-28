//! Pure-`std` MSDF text metrics loader & glyph quad emitter for `assets/fonts/himalayan_msdf.json`.

use crate::lib::json::JsonValue;
use crate::vulkan::renderer::UiVertex;
use std::collections::HashMap;

#[derive(Copy, Clone, Debug)]
pub struct MsdfGlyph {
    pub advance: f32,
    /// Baseline-relative offsets multiplied by pixel size (Y-down: top < bottom).
    pub plane_left: f32,
    pub plane_top: f32,
    pub plane_right: f32,
    pub plane_bottom: f32,
    /// Normalized `[0, 1]` texture coordinates in the `1024x1024` MSDF atlas (v=0 is top).
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
    pub has_quad: bool,
}

#[derive(Clone, Debug)]
pub struct MsdfFont {
    pub atlas_w: f32,
    pub atlas_h: f32,
    pub line_height: f32,
    pub ascender: f32,
    pub descender: f32,
    glyphs: HashMap<u32, MsdfGlyph>,
    kerning: HashMap<(u32, u32), f32>,
}

impl MsdfFont {
    pub fn load_embedded() -> Self {
        let json_str = include_str!("../../assets/fonts/himalayan_msdf.json");
        Self::from_json_str(json_str).expect("embedded himalayan_msdf.json must be valid")
    }

    pub fn from_json_str(src: &str) -> Result<Self, String> {
        let root = JsonValue::parse(src).map_err(|e| e.to_string())?;
        let atlas = root.get("atlas").ok_or("missing atlas object")?;
        let atlas_w = atlas.get("width").and_then(|v| v.as_f32()).unwrap_or(1024.0);
        let atlas_h = atlas.get("height").and_then(|v| v.as_f32()).unwrap_or(1024.0);
        let y_origin_top = atlas
            .get("yOrigin")
            .and_then(|v| v.as_str())
            .unwrap_or("top")
            .eq_ignore_ascii_case("top");

        let metrics = root.get("metrics").ok_or("missing metrics object")?;
        let line_height = metrics.get("lineHeight").and_then(|v| v.as_f32()).unwrap_or(1.24);
        let ascender = metrics.get("ascender").and_then(|v| v.as_f32()).unwrap_or(0.84);
        let descender = metrics.get("descender").and_then(|v| v.as_f32()).unwrap_or(-0.24);

        let mut glyphs = HashMap::new();
        if let Some(arr) = root.get("glyphs").and_then(|v| v.as_array()) {
            for item in arr {
                let code = item.get("unicode").and_then(|v| v.as_i64()).unwrap_or(0) as u32;
                let advance = item.get("advance").and_then(|v| v.as_f32()).unwrap_or(0.35);

                if let (Some(pb), Some(ab)) = (item.get("planeBounds"), item.get("atlasBounds")) {
                    let pl = pb.get("left").and_then(|v| v.as_f32()).unwrap_or(0.0);
                    let pr = pb.get("right").and_then(|v| v.as_f32()).unwrap_or(0.0);
                    let pt_raw = pb.get("top").and_then(|v| v.as_f32()).unwrap_or(0.0);
                    let pb_raw = pb.get("bottom").and_then(|v| v.as_f32()).unwrap_or(0.0);

                    // Normalize baseline-relative Y to Y-down screen convention (top < bottom).
                    let (plane_top, plane_bottom) = if pt_raw <= pb_raw {
                        (pt_raw, pb_raw)
                    } else {
                        (-pt_raw, -pb_raw)
                    };

                    let al = ab.get("left").and_then(|v| v.as_f32()).unwrap_or(0.0);
                    let ar = ab.get("right").and_then(|v| v.as_f32()).unwrap_or(0.0);
                    let at_raw = ab.get("top").and_then(|v| v.as_f32()).unwrap_or(0.0);
                    let ab_raw = ab.get("bottom").and_then(|v| v.as_f32()).unwrap_or(0.0);

                    let (v0, v1) = if y_origin_top {
                        (at_raw.min(ab_raw) / atlas_h, at_raw.max(ab_raw) / atlas_h)
                    } else {
                        (
                            1.0 - at_raw.max(ab_raw) / atlas_h,
                            1.0 - at_raw.min(ab_raw) / atlas_h,
                        )
                    };

                    glyphs.insert(
                        code,
                        MsdfGlyph {
                            advance,
                            plane_left: pl,
                            plane_top,
                            plane_right: pr,
                            plane_bottom,
                            u0: al / atlas_w,
                            v0,
                            u1: ar / atlas_w,
                            v1,
                            has_quad: true,
                        },
                    );
                } else {
                    glyphs.insert(
                        code,
                        MsdfGlyph {
                            advance,
                            plane_left: 0.0,
                            plane_top: 0.0,
                            plane_right: 0.0,
                            plane_bottom: 0.0,
                            u0: 0.0,
                            v0: 0.0,
                            u1: 0.0,
                            v1: 0.0,
                            has_quad: false,
                        },
                    );
                }
            }
        }

        let mut kerning = HashMap::new();
        if let Some(karr) = root.get("kerning").and_then(|v| v.as_array()) {
            for k in karr {
                let u1 = k.get("unicode1").and_then(|v| v.as_i64()).unwrap_or(0) as u32;
                let u2 = k.get("unicode2").and_then(|v| v.as_i64()).unwrap_or(0) as u32;
                let adv = k.get("advance").and_then(|v| v.as_f32()).unwrap_or(0.0);
                kerning.insert((u1, u2), adv);
            }
        }

        Ok(Self {
            atlas_w,
            atlas_h,
            line_height,
            ascender,
            descender,
            glyphs,
            kerning,
        })
    }

    #[inline]
    pub fn glyph_or_fallback(&self, ch: char) -> Option<&MsdfGlyph> {
        let code = ch as u32;
        self.glyphs.get(&code).or_else(|| self.glyphs.get(&(b'?' as u32)))
    }

    #[inline]
    pub fn kern(&self, prev: char, cur: char) -> f32 {
        self.kerning
            .get(&(prev as u32, cur as u32))
            .copied()
            .unwrap_or(0.0)
    }

    pub fn measure_line(&self, text: &str, px_size: f32) -> f32 {
        let mut w = 0.0f32;
        let mut prev: Option<char> = None;
        for ch in text.chars() {
            if let Some(p) = prev {
                w += self.kern(p, ch) * px_size;
            }
            if let Some(g) = self.glyph_or_fallback(ch) {
                w += g.advance * px_size;
            } else {
                w += 0.35 * px_size;
            }
            prev = Some(ch);
        }
        w
    }

    pub fn wrap_lines(&self, text: &str, px_size: f32, max_width: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for para in text.split('\n') {
            if para.is_empty() {
                lines.push(String::new());
                continue;
            }
            let mut cur = String::new();
            let mut cur_w = 0.0f32;
            let space_w = self.measure_line(" ", px_size);
            for word in para.split(' ') {
                let word_w = self.measure_line(word, px_size);
                if !cur.is_empty() && cur_w + space_w + word_w > max_width {
                    lines.push(std::mem::take(&mut cur));
                    cur_w = 0.0;
                }
                if !cur.is_empty() {
                    cur.push(' ');
                    cur_w += space_w;
                }
                cur.push_str(word);
                cur_w += word_w;
            }
            lines.push(cur);
        }
        if lines.is_empty() {
            lines.push(String::new());
        }
        lines
    }

    /// Emits MSDF textured quads encoding UV.x with `+2.0` so `ui.frag` selects `u_msdf_font`.
    #[allow(clippy::too_many_arguments)]
    pub fn push_line_vertices(
        &self,
        verts: &mut Vec<UiVertex>,
        indices: &mut Vec<u32>,
        text: &str,
        x: f32,
        top_y: f32,
        px_size: f32,
        color: u32,
    ) -> f32 {
        let baseline_y = top_y + self.ascender * px_size;
        let mut pen_x = x;
        let mut prev: Option<char> = None;

        for ch in text.chars() {
            if let Some(p) = prev {
                pen_x += self.kern(p, ch) * px_size;
            }
            if let Some(g) = self.glyph_or_fallback(ch) {
                if g.has_quad {
                    let gx0 = pen_x + g.plane_left * px_size;
                    let gx1 = pen_x + g.plane_right * px_size;
                    let gy0 = baseline_y + g.plane_top * px_size;
                    let gy1 = baseline_y + g.plane_bottom * px_size;
                    // +2.0 signals `ui.frag` to read binding 1 (`u_msdf_font`)
                    let u0 = g.u0 + 2.0;
                    let u1 = g.u1 + 2.0;
                    let base = verts.len() as u32;
                    verts.push(UiVertex { pos: [gx0, gy0], uv: [u0, g.v0], color });
                    verts.push(UiVertex { pos: [gx1, gy0], uv: [u1, g.v0], color });
                    verts.push(UiVertex { pos: [gx1, gy1], uv: [u1, g.v1], color });
                    verts.push(UiVertex { pos: [gx0, gy1], uv: [u0, g.v1], color });
                    indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
                }
                pen_x += g.advance * px_size;
            } else {
                pen_x += 0.35 * px_size;
            }
            prev = Some(ch);
        }
        pen_x - x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_embedded_himalayan_msdf_json_and_kerning() {
        let font = MsdfFont::load_embedded();
        assert_eq!(font.atlas_w as i32, 1024);
        assert_eq!(font.atlas_h as i32, 1024);
        let ga = font.glyph_or_fallback('A').expect("glyph A");
        assert!(ga.has_quad);
        assert!(ga.plane_top < ga.plane_bottom, "expected Y-down normalized plane bounds");
        assert!(ga.v0 < ga.v1 && ga.u0 < ga.u1);
        let gg = font.glyph_or_fallback('g').expect("glyph g");
        assert!(gg.plane_bottom > 0.0, "descender of g must fall below baseline");
        let w = font.measure_line("Hearthlight", 20.0);
        assert!(w > 50.0);
    }
}
