//! Interactive cozy widgets, scissor-clipped draw batcher, scrollbar, sliders, dropdowns & text inputs.

use crate::ui::layout::{Align, Rect};
use crate::ui::msdf_font::MsdfFont;
use crate::ui::style::{rgba, BoxStyle, UiTheme};
use crate::vulkan::renderer::{UiDrawBatch, UiVertex};
use crate::win32::{VK_BACK, VK_DELETE, VK_END, VK_HOME, VK_LEFT, VK_RIGHT};
use std::collections::HashMap;

const ATLAS_W: f32 = 256.0;
const ATLAS_H: f32 = 192.0;

#[derive(Clone, Debug)]
pub struct UiInputFrame<'a> {
    pub mx: f32,
    pub my: f32,
    pub left_down: bool,
    pub left_pressed: bool,
    pub left_released: bool,
    pub right_pressed: bool,
    pub wheel_delta: f32,
    pub typed_chars: &'a [char],
    pub keys_pressed: &'a [bool; 256],
    pub ctrl_down: bool,
    pub copy_pressed: bool,
    pub cut_pressed: bool,
    pub paste_text: Option<&'a str>,
    pub select_all_pressed: bool,
}

/// Persisted widget state across frames (scroll offsets, focused inputs, active slider drag, open dropdown).
#[derive(Clone, Debug, Default)]
pub struct WidgetState {
    pub focused_input: Option<String>,
    pub inputs: HashMap<String, String>,
    pub cursors: HashMap<String, usize>,
    pub select_all: HashMap<String, bool>,
    pub scrolls: HashMap<String, f32>,
    pub active_drag: Option<String>,
    pub scroll_drag_offset: f32,
    pub open_dropdown: Option<String>,
    pub open_dropdown_rect: Option<Rect>,
    pub open_dropdown_header: Option<Rect>,
    pub hover_tooltip: Option<String>,
    pub blink_accum: f32,
}

impl WidgetState {
    pub fn input_text(&self, id: &str) -> &str {
        self.inputs.get(id).map(String::as_str).unwrap_or("")
    }

    pub fn set_input_text(&mut self, id: &str, text: String) {
        let len = text.chars().count();
        self.inputs.insert(id.to_string(), text);
        self.cursors.insert(id.to_string(), len);
        self.select_all.insert(id.to_string(), false);
    }

    /// Processes keyboard, Ctrl+A/C/X/V clipboard, and cursor navigation for the focused TextInput.
    /// Returns text to write to the system clipboard when Copy or Cut was triggered.
    pub fn handle_focused_text_input(
        &mut self,
        input: &UiInputFrame<'_>,
        max_chars: usize,
    ) -> Option<String> {
        let Some(ref active_id) = self.focused_input else {
            return None;
        };
        let entry = self.inputs.entry(active_id.clone()).or_default();
        let cursor = self.cursors.entry(active_id.clone()).or_insert_with(|| entry.chars().count());
        *cursor = (*cursor).min(entry.chars().count());
        let sel_all = self.select_all.entry(active_id.clone()).or_insert(false);

        if input.select_all_pressed {
            *sel_all = !entry.is_empty();
            *cursor = entry.chars().count();
            return None;
        }
        if input.copy_pressed {
            return if !entry.is_empty() {
                Some(entry.clone())
            } else {
                None
            };
        }
        if input.cut_pressed {
            if entry.is_empty() {
                return None;
            }
            let cut = entry.clone();
            entry.clear();
            *cursor = 0;
            *sel_all = false;
            return Some(cut);
        }
        if let Some(pasted) = input.paste_text {
            if *sel_all {
                entry.clear();
                *cursor = 0;
                *sel_all = false;
            }
            for ch in pasted.chars() {
                if matches!(ch, '\r' | '\n') {
                    continue;
                }
                if !ch.is_control() && entry.chars().count() < max_chars {
                    let byte_idx = char_to_byte(entry, *cursor);
                    entry.insert(byte_idx, ch);
                    *cursor += 1;
                }
            }
        }

        for &ch in input.typed_chars {
            if !ch.is_control() {
                if *sel_all {
                    entry.clear();
                    *cursor = 0;
                    *sel_all = false;
                }
                if entry.chars().count() < max_chars {
                    let byte_idx = char_to_byte(entry, *cursor);
                    entry.insert(byte_idx, ch);
                    *cursor += 1;
                }
            }
        }
        if input.keys_pressed[VK_BACK] {
            if *sel_all {
                entry.clear();
                *cursor = 0;
                *sel_all = false;
            } else if *cursor > 0 {
                let b0 = char_to_byte(entry, *cursor - 1);
                let b1 = char_to_byte(entry, *cursor);
                entry.replace_range(b0..b1, "");
                *cursor -= 1;
            }
        }
        if input.keys_pressed[VK_DELETE] {
            if *sel_all {
                entry.clear();
                *cursor = 0;
                *sel_all = false;
            } else if *cursor < entry.chars().count() {
                let b0 = char_to_byte(entry, *cursor);
                let b1 = char_to_byte(entry, *cursor + 1);
                entry.replace_range(b0..b1, "");
            }
        }
        if input.keys_pressed[VK_LEFT] {
            *sel_all = false;
            if *cursor > 0 {
                *cursor -= 1;
            }
        }
        if input.keys_pressed[VK_RIGHT] {
            *sel_all = false;
            if *cursor < entry.chars().count() {
                *cursor += 1;
            }
        }
        if input.keys_pressed[VK_HOME] {
            *sel_all = false;
            *cursor = 0;
        }
        if input.keys_pressed[VK_END] {
            *sel_all = false;
            *cursor = entry.chars().count();
        }
        None
    }
}

#[inline]
fn char_to_byte(s: &str, char_idx: usize) -> usize {
    s.char_indices().nth(char_idx).map_or(s.len(), |(b, _)| b)
}

fn fit_text_with_ellipsis<'a>(
    font: &MsdfFont,
    text: &'a str,
    px_size: f32,
    max_w: f32,
) -> std::borrow::Cow<'a, str> {
    if font.measure_line(text, px_size) <= max_w + 0.5 {
        return std::borrow::Cow::Borrowed(text);
    }
    let ell = "...";
    let ell_w = font.measure_line(ell, px_size);
    if max_w <= ell_w {
        return std::borrow::Cow::Borrowed("");
    }
    let target = max_w - ell_w;
    let mut end_byte = 0usize;
    for (idx, ch) in text.char_indices() {
        let next = idx + ch.len_utf8();
        if font.measure_line(&text[..next], px_size) > target {
            break;
        }
        end_byte = next;
    }
    std::borrow::Cow::Owned(format!("{}{ell}", &text[..end_byte]))
}

/// Immediate-mode geometry + scissor batch collector for UI quads, icons, and MSDF text.
pub struct UiBatchBuilder {
    pub verts: Vec<UiVertex>,
    pub indices: Vec<u32>,
    pub batches: Vec<UiDrawBatch>,
    clip_stack: Vec<Rect>,
    current_batch_start: u32,
}

impl UiBatchBuilder {
    pub fn new(win_w: f32, win_h: f32) -> Self {
        let full = Rect { x: 0.0, y: 0.0, w: win_w, h: win_h };
        Self {
            verts: Vec::with_capacity(4096),
            indices: Vec::with_capacity(6144),
            batches: Vec::with_capacity(8),
            clip_stack: vec![full],
            current_batch_start: 0,
        }
    }

    #[inline]
    pub fn active_clip(&self) -> Rect {
        *self.clip_stack.last().unwrap()
    }

    pub fn push_clip(&mut self, rect: Rect) {
        self.flush_batch();
        let combined = self.active_clip().intersect(rect);
        self.clip_stack.push(combined);
    }

    pub fn pop_clip(&mut self) {
        if self.clip_stack.len() > 1 {
            self.flush_batch();
            self.clip_stack.pop();
        }
    }

    fn flush_batch(&mut self) {
        let end = self.indices.len() as u32;
        if end > self.current_batch_start {
            self.batches.push(UiDrawBatch {
                clip: self.active_clip().to_clip(),
                index_offset: self.current_batch_start,
                index_count: end - self.current_batch_start,
            });
            self.current_batch_start = end;
        }
    }

    pub fn finish(&mut self) {
        self.flush_batch();
    }

    #[inline]
    pub fn push_rect(&mut self, r: Rect, color: u32) {
        if r.w <= 0.0 || r.h <= 0.0 || (color >> 24) == 0 {
            return;
        }
        let base = self.verts.len() as u32;
        self.verts.push(UiVertex { pos: [r.x, r.y], uv: [-1.0, -1.0], color });
        self.verts.push(UiVertex { pos: [r.x + r.w, r.y], uv: [-1.0, -1.0], color });
        self.verts.push(UiVertex { pos: [r.x + r.w, r.y + r.h], uv: [-1.0, -1.0], color });
        self.verts.push(UiVertex { pos: [r.x, r.y + r.h], uv: [-1.0, -1.0], color });
        self.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    pub fn push_border(&mut self, r: Rect, thickness: f32, color: u32) {
        let t = thickness.max(1.0);
        self.push_rect(Rect { x: r.x, y: r.y, w: r.w, h: t }, color);
        self.push_rect(Rect { x: r.x, y: r.y + r.h - t, w: r.w, h: t }, color);
        self.push_rect(Rect { x: r.x, y: r.y + t, w: t, h: (r.h - t * 2.0).max(0.0) }, color);
        self.push_rect(
            Rect { x: r.x + r.w - t, y: r.y + t, w: t, h: (r.h - t * 2.0).max(0.0) },
            color,
        );
    }

    pub fn push_cozy_panel(&mut self, r: Rect, style: BoxStyle, scale: f32, drop_shadow: bool) {
        if drop_shadow {
            self.push_rect(
                Rect {
                    x: r.x + 5.0 * scale,
                    y: r.y + 8.0 * scale,
                    w: r.w,
                    h: r.h,
                },
                rgba(4, 7, 13, 145),
            );
        }
        self.push_rect(r, style.bg);
        let bw = (style.border_width * scale).max(1.0);
        self.push_border(r, bw, style.border);
        if r.w > 12.0 && r.h > 12.0 {
            // Signature top glass catchlight bar
            self.push_rect(
                Rect { x: r.x + bw, y: r.y + bw, w: (r.w - bw * 2.0).max(0.0), h: (1.5 * scale).max(1.0) },
                (style.accent & 0x00FF_FFFF) | 0x4C00_0000,
            );
        }
    }

    pub fn push_item_icon(&mut self, r: Rect, block_id: u8, tint: u32) {
        if block_id == 0 {
            return;
        }
        let id = block_id as usize;
        let cx = ((id % 12) * 20) as f32;
        let cy = ((id / 12) * 20) as f32;
        let u0 = cx / ATLAS_W;
        let v0 = cy / ATLAS_H;
        let u1 = (cx + 20.0) / ATLAS_W;
        let v1 = (cy + 20.0) / ATLAS_H;
        let base = self.verts.len() as u32;
        self.verts.push(UiVertex { pos: [r.x, r.y], uv: [u0, v0], color: tint });
        self.verts.push(UiVertex { pos: [r.x + r.w, r.y], uv: [u1, v0], color: tint });
        self.verts.push(UiVertex { pos: [r.x + r.w, r.y + r.h], uv: [u1, v1], color: tint });
        self.verts.push(UiVertex { pos: [r.x, r.y + r.h], uv: [u0, v1], color: tint });
        self.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    pub fn push_label(
        &mut self,
        font: &MsdfFont,
        text: &str,
        r: Rect,
        px_size: f32,
        color: u32,
        align: Align,
    ) {
        if text.is_empty() {
            return;
        }
        let w = font.measure_line(text, px_size);
        let x = match align {
            Align::Start => r.x,
            Align::Center => r.x + (r.w - w) * 0.5,
            Align::End => r.x + r.w - w,
        };
        let y = r.y + (r.h - font.line_height * px_size) * 0.5;
        font.push_line_vertices(&mut self.verts, &mut self.indices, text, x, y, px_size, color);
    }

    pub fn push_label_fit(
        &mut self,
        font: &MsdfFont,
        text: &str,
        r: Rect,
        px_size: f32,
        color: u32,
        align: Align,
    ) {
        if text.is_empty() || r.w <= 4.0 {
            return;
        }
        let fitted = fit_text_with_ellipsis(font, text, px_size, r.w);
        if !fitted.is_empty() {
            self.push_label(font, &fitted, r, px_size, color, align);
        }
    }

    pub fn push_wrapped_text(
        &mut self,
        font: &MsdfFont,
        text: &str,
        r: Rect,
        px_size: f32,
        color: u32,
        align: Align,
    ) -> f32 {
        let lines = font.wrap_lines(text, px_size, r.w.max(24.0));
        let lh = font.line_height * px_size;
        let mut y = r.y;
        for line in &lines {
            let w = font.measure_line(line, px_size);
            let x = match align {
                Align::Start => r.x,
                Align::Center => r.x + (r.w - w) * 0.5,
                Align::End => r.x + r.w - w,
            };
            font.push_line_vertices(&mut self.verts, &mut self.indices, line, x, y, px_size, color);
            y += lh;
        }
        lines.len() as f32 * lh
    }
}

/// Interactive button returning `true` when clicked inside the active clip region.
#[allow(clippy::too_many_arguments)]
pub fn draw_button(
    b: &mut UiBatchBuilder,
    theme: &UiTheme,
    font: &MsdfFont,
    input: &UiInputFrame<'_>,
    r: Rect,
    label: &str,
    variant: &str,
    scale: f32,
) -> bool {
    let st = theme.button_style(variant);
    let inside = r.contains(input.mx, input.my) && b.active_clip().contains(input.mx, input.my);
    let bg = if inside && input.left_down {
        st.pressed
    } else if inside {
        st.hover
    } else {
        st.bg
    };
    b.push_rect(r, bg);
    if inside {
        b.push_rect(
            Rect { x: r.x + 1.5, y: r.y + 1.5, w: (r.w - 3.0).max(0.0), h: (1.5 * scale).max(1.0) },
            rgba(220, 244, 255, 55),
        );
    }
    b.push_border(r, (1.5 * scale).max(1.0), if inside { theme.color("border_brass", st.border) } else { st.border });
    let tsize = theme.typo("body").size * scale;
    b.push_label_fit(font, label, r.inset(6.0 * scale), tsize, st.text, Align::Center);
    inside && input.left_pressed
}

/// Interactive horizontal numeric slider returning `true` when value changed.
#[allow(clippy::too_many_arguments)]
pub fn draw_slider(
    b: &mut UiBatchBuilder,
    theme: &UiTheme,
    font: &MsdfFont,
    ws: &mut WidgetState,
    input: &UiInputFrame<'_>,
    id: &str,
    r: Rect,
    label: &str,
    val: &mut f32,
    min: f32,
    max: f32,
    step: f32,
    scale: f32,
) -> bool {
    let track_h = (10.0 * scale).max(6.0);
    let track_r = Rect {
        x: r.x + 4.0 * scale,
        y: r.y + r.h - track_h - 4.0 * scale,
        w: (r.w - 8.0 * scale).max(20.0),
        h: track_h,
    };
    let hit_r = Rect {
        x: track_r.x - 6.0 * scale,
        y: track_r.y - 8.0 * scale,
        w: track_r.w + 12.0 * scale,
        h: track_h + 16.0 * scale,
    };
    let hover = hit_r.contains(input.mx, input.my) && b.active_clip().contains(input.mx, input.my);
    if hover && input.left_pressed {
        ws.active_drag = Some(id.to_string());
    }
    let dragging = ws.active_drag.as_deref() == Some(id) && input.left_down;
    let mut changed = false;
    if dragging {
        let t = ((input.mx - track_r.x) / track_r.w.max(1.0)).clamp(0.0, 1.0);
        let raw = min + t * (max - min);
        let snapped = if step > 1e-6 {
            ((raw / step).round() * step).clamp(min, max)
        } else {
            raw.clamp(min, max)
        };
        if (snapped - *val).abs() > 1e-5 {
            *val = snapped;
            changed = true;
        }
    }

    let ts = theme.typo("caption").size * scale;
    b.push_label(
        font,
        label,
        Rect { x: r.x + 4.0 * scale, y: r.y, w: r.w * 0.72, h: r.h * 0.56 },
        ts,
        theme.color("text_primary", 0xFFF5_EAD8),
        Align::Start,
    );
    let val_txt = if step >= 1.0 - 1e-4 {
        format!("{}", val.round() as i32)
    } else {
        format!("{val:.2}")
    };
    b.push_label(
        font,
        &val_txt,
        Rect { x: r.x + r.w * 0.65, y: r.y, w: r.w * 0.35 - 4.0 * scale, h: r.h * 0.56 },
        ts,
        theme.color("text_gold", 0xFFF0_BD6B),
        Align::End,
    );

    b.push_rect(track_r, theme.color("track_bg", 0xEB0C_0F14));
    b.push_border(track_r, 1.0, theme.color("border_subtle", 0xFF27_3445));
    let norm = ((*val - min) / (max - min).max(1e-5)).clamp(0.0, 1.0);
    let fill_w = track_r.w * norm;
    b.push_rect(
        Rect { x: track_r.x, y: track_r.y, w: fill_w, h: track_r.h },
        theme.color("accent_moss", 0xFF6C_A97F),
    );
    let knob_w = 12.0 * scale;
    let knob_h = 18.0 * scale;
    let knob_x = track_r.x + fill_w - knob_w * 0.5;
    let knob_y = track_r.y + (track_r.h - knob_h) * 0.5;
    b.push_rect(
        Rect { x: knob_x, y: knob_y, w: knob_w, h: knob_h },
        if dragging || hover {
            theme.color("text_gold", 0xFFF0_BD6B)
        } else {
            theme.color("accent_honey", 0xFF4E_A5DD)
        },
    );
    b.push_border(Rect { x: knob_x, y: knob_y, w: knob_w, h: knob_h }, 1.0, theme.color("panel_inset", 0xEC0D_1116));

    changed
}

/// Interactive toggle switch returning `true` when toggled.
#[allow(clippy::too_many_arguments)]
pub fn draw_toggle(
    b: &mut UiBatchBuilder,
    theme: &UiTheme,
    font: &MsdfFont,
    input: &UiInputFrame<'_>,
    r: Rect,
    label: &str,
    on: &mut bool,
    scale: f32,
) -> bool {
    let hover = r.contains(input.mx, input.my) && b.active_clip().contains(input.mx, input.my);
    let clicked = hover && input.left_pressed;
    if clicked {
        *on = !*on;
    }
    let ts = theme.typo("caption").size * scale;
    b.push_label(
        font,
        label,
        Rect { x: r.x + 4.0 * scale, y: r.y, w: r.w - 64.0 * scale, h: r.h },
        ts,
        theme.color("text_primary", 0xFFF5_EAD8),
        Align::Start,
    );
    let pill_w = 48.0 * scale;
    let pill_h = 22.0 * scale;
    let pill_r = Rect {
        x: r.x + r.w - pill_w - 4.0 * scale,
        y: r.y + (r.h - pill_h) * 0.5,
        w: pill_w,
        h: pill_h,
    };
    b.push_rect(
        pill_r,
        if *on {
            theme.color("btn_primary", 0xFF43_6B4A)
        } else {
            theme.color("track_bg", 0xEB0C_0F14)
        },
    );
    b.push_border(
        pill_r,
        1.5,
        if hover {
            theme.color("border_brass", 0xFF4C_97C9)
        } else {
            theme.color("border_wood", 0xFF36_506B)
        },
    );
    let knob_s = pill_h - 6.0 * scale;
    let knob_x = if *on {
        pill_r.x + pill_r.w - knob_s - 3.0 * scale
    } else {
        pill_r.x + 3.0 * scale
    };
    b.push_rect(
        Rect {
            x: knob_x,
            y: pill_r.y + 3.0 * scale,
            w: knob_s,
            h: knob_s,
        },
        if *on {
            theme.color("text_gold", 0xFFF0_BD6B)
        } else {
            theme.color("text_secondary", 0xFF9B_B6CB)
        },
    );
    clicked
}

/// Interactive single-line TextInput with blinking caret, selection & clipboard support.
#[allow(clippy::too_many_arguments)]
pub fn draw_text_input(
    b: &mut UiBatchBuilder,
    theme: &UiTheme,
    font: &MsdfFont,
    ws: &mut WidgetState,
    input: &UiInputFrame<'_>,
    id: &str,
    r: Rect,
    placeholder: &str,
    max_len: usize,
    scale: f32,
) -> Option<String> {
    let inside = r.contains(input.mx, input.my) && b.active_clip().contains(input.mx, input.my);
    if input.left_pressed {
        if inside {
            ws.focused_input = Some(id.to_string());
            let len = ws.input_text(id).chars().count();
            ws.cursors.insert(id.to_string(), len);
            ws.select_all.insert(id.to_string(), false);
        } else if ws.focused_input.as_deref() == Some(id) {
            ws.focused_input = None;
            ws.select_all.insert(id.to_string(), false);
        }
    }
    let focused = ws.focused_input.as_deref() == Some(id);
    let mut copy_out = None;
    if focused {
        copy_out = ws.handle_focused_text_input(input, max_len);
    }

    b.push_rect(r, theme.color("panel_inset", 0xEC0D_1116));
    b.push_border(
        r,
        (1.5 * scale).max(1.0),
        if focused {
            theme.color("border_brass", 0xFF4C_97C9)
        } else if inside {
            theme.color("border_wood", 0xFF36_506B)
        } else {
            theme.color("border_subtle", 0xFF27_3445)
        },
    );

    let pad_x = 8.0 * scale;
    let text_rect = Rect {
        x: r.x + pad_x,
        y: r.y,
        w: (r.w - pad_x * 2.0).max(4.0),
        h: r.h,
    };
    b.push_clip(text_rect);
    let ts = theme.typo("caption").size * scale;
    let txt = ws.inputs.get(id).map(String::as_str).unwrap_or("");
    let cursor_chars = *ws.cursors.get(id).unwrap_or(&0);
    let sel_all = focused && *ws.select_all.get(id).unwrap_or(&false);
    let prefix: String = txt.chars().take(cursor_chars).collect();
    let prefix_w = font.measure_line(&prefix, ts);
    let scroll_x = (prefix_w - (text_rect.w - 8.0 * scale)).max(0.0);

    let draw_r = Rect {
        x: text_rect.x - scroll_x,
        y: text_rect.y,
        w: text_rect.w + scroll_x,
        h: text_rect.h,
    };
    if txt.is_empty() {
        b.push_label(
            font,
            placeholder,
            text_rect,
            ts,
            theme.color("text_muted", 0xFF67_7E92),
            Align::Start,
        );
    } else {
        if sel_all {
            let full_w = font.measure_line(txt, ts);
            b.push_rect(
                Rect {
                    x: (text_rect.x - scroll_x).max(text_rect.x),
                    y: text_rect.y + 4.0 * scale,
                    w: (full_w + 2.0).min(text_rect.w),
                    h: (text_rect.h - 8.0 * scale).max(4.0),
                },
                rgba(76, 151, 201, 115),
            );
        }
        b.push_label(
            font,
            txt,
            draw_r,
            ts,
            theme.color("text_primary", 0xFFF5_EAD8),
            Align::Start,
        );
    }
    if focused && ((ws.blink_accum * 2.0) as i32 % 2 == 0) {
        let cx = text_rect.x + prefix_w - scroll_x;
        b.push_rect(
            Rect {
                x: cx,
                y: text_rect.y + 5.0 * scale,
                w: (2.0 * scale).max(1.5),
                h: (text_rect.h - 10.0 * scale).max(4.0),
            },
            theme.color("text_gold", 0xFFF0_BD6B),
        );
    }
    b.pop_clip();
    copy_out
}

/// Progress bar (`fraction` in `0.0..=1.0`).
pub fn draw_progress_bar(
    b: &mut UiBatchBuilder,
    theme: &UiTheme,
    font: &MsdfFont,
    r: Rect,
    fraction: f32,
    scale: f32,
) {
    let frac = fraction.clamp(0.0, 1.0);
    b.push_rect(r, theme.color("track_bg", 0xEB0C_0F14));
    b.push_border(r, (1.5 * scale).max(1.0), theme.color("border_wood", 0xFF36_506B));
    let inner = r.inset(2.0 * scale);
    if frac > 0.005 {
        b.push_rect(
            Rect { x: inner.x, y: inner.y, w: inner.w * frac, h: inner.h },
            theme.color("accent_honey", 0xFF4E_A5DD),
        );
    }
    let pct = format!("{:.0}%", frac * 100.0);
    let ts = theme.typo("small").size * scale;
    b.push_label(font, &pct, r, ts, theme.color("text_primary", 0xFFF5_EAD8), Align::Center);
}

/// Renders vertical scrollbar thumb on the right edge of a ScrollView viewport and handles wheel + thumb drag.
#[allow(clippy::too_many_arguments)]
pub fn handle_scroll_view_bar(
    b: &mut UiBatchBuilder,
    theme: &UiTheme,
    ws: &mut WidgetState,
    input: &UiInputFrame<'_>,
    scroll_id: &str,
    view_r: Rect,
    content_h: f32,
    scale: f32,
) {
    let max_scroll = (content_h - view_r.h).max(0.0);
    let offset = ws.scrolls.entry(scroll_id.to_string()).or_insert(0.0);
    *offset = offset.clamp(0.0, max_scroll);

    if view_r.contains(input.mx, input.my) && input.wheel_delta.abs() > 1e-4 {
        *offset = (*offset - input.wheel_delta * 36.0 * scale).clamp(0.0, max_scroll);
    }

    if max_scroll <= 1.0 {
        return;
    }

    let bar_w = 10.0 * scale;
    let track_r = Rect {
        x: view_r.x + view_r.w - bar_w - 2.0 * scale,
        y: view_r.y + 2.0 * scale,
        w: bar_w,
        h: (view_r.h - 4.0 * scale).max(16.0),
    };
    let thumb_h = ((view_r.h / content_h.max(1.0)) * track_r.h).clamp(24.0 * scale, track_r.h);
    let travel = (track_r.h - thumb_h).max(1.0);
    let mut t = (*offset / max_scroll).clamp(0.0, 1.0);
    let thumb_r = Rect {
        x: track_r.x + 1.0,
        y: track_r.y + t * travel,
        w: (track_r.w - 2.0).max(4.0),
        h: thumb_h,
    };

    let drag_id = format!("__scroll_{scroll_id}");
    if thumb_r.contains(input.mx, input.my) && input.left_pressed {
        ws.active_drag = Some(drag_id.clone());
        ws.scroll_drag_offset = input.my - thumb_r.y;
    } else if track_r.contains(input.mx, input.my) && input.left_pressed {
        let new_t = ((input.my - track_r.y - thumb_h * 0.5) / travel).clamp(0.0, 1.0);
        *offset = new_t * max_scroll;
        t = new_t;
    }

    let dragging = ws.active_drag.as_deref() == Some(drag_id.as_str()) && input.left_down;
    if dragging {
        let new_y = input.my - ws.scroll_drag_offset;
        let new_t = ((new_y - track_r.y) / travel).clamp(0.0, 1.0);
        *offset = new_t * max_scroll;
        t = new_t;
    }

    let final_thumb = Rect {
        x: track_r.x + 1.0,
        y: track_r.y + t * travel,
        w: (track_r.w - 2.0).max(4.0),
        h: thumb_h,
    };
    b.push_rect(track_r, theme.color("track_bg", 0xEB0C_0F14));
    b.push_rect(
        final_thumb,
        if dragging || final_thumb.contains(input.mx, input.my) {
            theme.color("scrollbar_thumb_hover", 0xFF59_81A7)
        } else {
            theme.color("scrollbar_thumb", 0xFF42_5E7A)
        },
    );
}
