//! Declarative YAML UI screen tree loader (`assets/ui/*.yaml`) and responsive geometry helpers.

use crate::lib::yaml::YamlValue;
use std::collections::HashMap;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Anchor {
    Center,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomCenter,
    Fill,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Justify {
    Start,
    SpaceBetween,
    Center,
}

#[derive(Clone, Debug)]
pub enum NodeKind {
    Panel,
    VStack,
    HStack,
    ScrollView { dynamic_source: Option<String> },
    Grid { cols: usize, rows: usize, slot_size: f32, binding: String },
    Label { text: String, typography: String },
    Text { text: String, typography: String },
    Button { label: String, action: String, variant: String },
    Slider { label: String, binding: String, min: f32, max: f32, step: f32 },
    Dropdown { label: String, binding: String, options: Vec<String> },
    Toggle { label: String, binding: String },
    Input { placeholder: String, max_len: usize },
    ProgressBar { binding: String },
    Spacer,
    Divider,
}

#[derive(Clone, Debug)]
pub struct UiNode {
    pub id: String,
    pub kind: NodeKind,
    pub anchor: Anchor,
    pub margin: [f32; 2],
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub gap: f32,
    pub align: Align,
    pub justify: Justify,
    pub style: String,
    pub children: Vec<UiNode>,
}

#[derive(Clone, Debug)]
pub struct ScreenLayout {
    pub screen: String,
    pub root: UiNode,
}

#[derive(Clone, Debug, Default)]
pub struct UiLayoutRegistry {
    screens: HashMap<String, ScreenLayout>,
}

impl UiLayoutRegistry {
    pub fn load_embedded() -> Self {
        let sources: [(&str, &str); 10] = [
            ("home", include_str!("../../assets/ui/home.yaml")),
            ("worlds", include_str!("../../assets/ui/worlds.yaml")),
            ("loading", include_str!("../../assets/ui/loading.yaml")),
            ("hud", include_str!("../../assets/ui/hud.yaml")),
            ("pause", include_str!("../../assets/ui/pause.yaml")),
            ("saving", include_str!("../../assets/ui/saving.yaml")),
            ("settings", include_str!("../../assets/ui/settings.yaml")),
            ("inventory", include_str!("../../assets/ui/inventory.yaml")),
            ("chat", include_str!("../../assets/ui/chat.yaml")),
            ("debug", include_str!("../../assets/ui/debug.yaml")),
        ];
        let mut screens = HashMap::new();
        for (name, yaml_src) in sources {
            let doc = YamlValue::parse(yaml_src)
                .unwrap_or_else(|e| panic!("failed parsing embedded {name}.yaml: {e}"));
            let layout = parse_screen_doc(&doc, name)
                .unwrap_or_else(|e| panic!("invalid UI tree in {name}.yaml: {e}"));
            screens.insert(name.to_string(), layout);
        }
        Self { screens }
    }

    #[inline]
    pub fn get(&self, name: &str) -> Option<&ScreenLayout> {
        self.screens.get(name)
    }
}

fn parse_screen_doc(doc: &YamlValue, fallback_name: &str) -> Result<ScreenLayout, String> {
    let screen = doc
        .get("screen")
        .and_then(|v| v.as_str())
        .unwrap_or(fallback_name)
        .to_string();
    let root = parse_node(doc, "panel")?;
    Ok(ScreenLayout { screen, root })
}

fn parse_node(v: &YamlValue, default_type: &str) -> Result<UiNode, String> {
    let typ = v.get("type").and_then(|x| x.as_str()).unwrap_or(default_type);
    let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let anchor = parse_anchor(v.get("anchor").and_then(|x| x.as_str()).unwrap_or("top_left"));
    let margin = parse_vec2(v.get("margin"), [0.0, 0.0]);
    let width = v.get("width").and_then(|x| x.as_f32());
    let height = v.get("height").and_then(|x| x.as_f32());
    let gap = v.get("gap").and_then(|x| x.as_f32()).unwrap_or(8.0);
    let align = parse_align(v.get("align").and_then(|x| x.as_str()).unwrap_or("start"));
    let justify = parse_justify(v.get("justify").and_then(|x| x.as_str()).unwrap_or("start"));
    let style = v.get("style").and_then(|x| x.as_str()).unwrap_or("").to_string();

    let mut children = Vec::new();
    if let Some(seq) = v.get("children").and_then(|x| x.as_seq()) {
        for c in seq {
            children.push(parse_node(c, "panel")?);
        }
    }

    let kind = match typ {
        "panel" => NodeKind::Panel,
        "vstack" => NodeKind::VStack,
        "hstack" => NodeKind::HStack,
        "scroll_view" => NodeKind::ScrollView {
            dynamic_source: v
                .get("dynamic_source")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string()),
        },
        "grid" => NodeKind::Grid {
            cols: v.get("cols").and_then(|x| x.as_i64()).unwrap_or(9).max(1) as usize,
            rows: v.get("rows").and_then(|x| x.as_i64()).unwrap_or(1).max(1) as usize,
            slot_size: v.get("slot_size").and_then(|x| x.as_f32()).unwrap_or(46.0),
            binding: v.get("binding").and_then(|x| x.as_str()).unwrap_or("hotbar").to_string(),
        },
        "label" => NodeKind::Label {
            text: v.get("text").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            typography: v.get("typography").and_then(|x| x.as_str()).unwrap_or("body").to_string(),
        },
        "text" => NodeKind::Text {
            text: v.get("text").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            typography: v.get("typography").and_then(|x| x.as_str()).unwrap_or("body").to_string(),
        },
        "button" => NodeKind::Button {
            label: v.get("label").and_then(|x| x.as_str()).unwrap_or("Button").to_string(),
            action: v.get("action").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            variant: v.get("variant").and_then(|x| x.as_str()).unwrap_or("secondary").to_string(),
        },
        "slider" => NodeKind::Slider {
            label: v.get("label").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            binding: v.get("binding").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            min: v.get("min").and_then(|x| x.as_f32()).unwrap_or(0.0),
            max: v.get("max").and_then(|x| x.as_f32()).unwrap_or(1.0),
            step: v.get("step").and_then(|x| x.as_f32()).unwrap_or(0.05),
        },
        "dropdown" => {
            let options = v
                .get("options")
                .and_then(|x| x.as_seq())
                .map(|s| s.iter().filter_map(|o| o.as_str().map(|st| st.to_string())).collect())
                .unwrap_or_default();
            NodeKind::Dropdown {
                label: v.get("label").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                binding: v.get("binding").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                options,
            }
        }
        "toggle" => NodeKind::Toggle {
            label: v.get("label").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            binding: v.get("binding").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        },
        "input" => NodeKind::Input {
            placeholder: v.get("placeholder").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            max_len: v.get("max_len").and_then(|x| x.as_i64()).unwrap_or(32).max(1) as usize,
        },
        "progress_bar" => NodeKind::ProgressBar {
            binding: v.get("binding").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        },
        "spacer" => NodeKind::Spacer,
        "divider" => NodeKind::Divider,
        other => return Err(format!("unknown YAML widget type `{other}`")),
    };

    Ok(UiNode {
        id,
        kind,
        anchor,
        margin,
        width,
        height,
        gap,
        align,
        justify,
        style,
        children,
    })
}

fn parse_anchor(s: &str) -> Anchor {
    match s {
        "center" => Anchor::Center,
        "top_right" => Anchor::TopRight,
        "bottom_left" => Anchor::BottomLeft,
        "bottom_center" => Anchor::BottomCenter,
        "fill" => Anchor::Fill,
        _ => Anchor::TopLeft,
    }
}

fn parse_align(s: &str) -> Align {
    match s {
        "center" => Align::Center,
        "right" | "end" => Align::End,
        _ => Align::Start,
    }
}

fn parse_justify(s: &str) -> Justify {
    match s {
        "space_between" => Justify::SpaceBetween,
        "center" => Justify::Center,
        _ => Justify::Start,
    }
}

fn parse_vec2(val: Option<&YamlValue>, fallback: [f32; 2]) -> [f32; 2] {
    let Some(seq) = val.and_then(|v| v.as_seq()) else {
        return fallback;
    };
    [
        seq.first().and_then(|v| v.as_f32()).unwrap_or(fallback[0]),
        seq.get(1).and_then(|v| v.as_f32()).unwrap_or(fallback[1]),
    ]
}

#[derive(Copy, Clone, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    #[inline]
    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }

    #[inline]
    pub fn inset(self, pad: f32) -> Self {
        Self {
            x: self.x + pad,
            y: self.y + pad,
            w: (self.w - pad * 2.0).max(0.0),
            h: (self.h - pad * 2.0).max(0.0),
        }
    }

    #[inline]
    pub fn intersect(self, other: Self) -> Self {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = (self.x + self.w).min(other.x + other.w);
        let y1 = (self.y + self.h).min(other.y + other.h);
        Self {
            x: x0,
            y: y0,
            w: (x1 - x0).max(0.0),
            h: (y1 - y0).max(0.0),
        }
    }

    #[inline]
    pub fn to_clip(self) -> [i32; 4] {
        [
            self.x.floor() as i32,
            self.y.floor() as i32,
            (self.x + self.w).ceil() as i32,
            (self.y + self.h).ceil() as i32,
        ]
    }
}

pub fn anchor_rect(parent: Rect, w: f32, h: f32, anchor: Anchor, margin: [f32; 2], scale: f32) -> Rect {
    let mx = margin[0] * scale;
    let my = margin[1] * scale;
    match anchor {
        Anchor::Fill => parent,
        Anchor::Center => Rect {
            x: parent.x + (parent.w - w) * 0.5 + mx,
            y: parent.y + (parent.h - h) * 0.5 + my,
            w,
            h,
        },
        Anchor::TopLeft => Rect {
            x: parent.x + mx,
            y: parent.y + my,
            w,
            h,
        },
        Anchor::TopRight => Rect {
            x: parent.x + parent.w - w - mx,
            y: parent.y + my,
            w,
            h,
        },
        Anchor::BottomLeft => Rect {
            x: parent.x + mx,
            y: parent.y + parent.h - h - my,
            w,
            h,
        },
        Anchor::BottomCenter => Rect {
            x: parent.x + (parent.w - w) * 0.5 + mx,
            y: parent.y + parent.h - h - my,
            w,
            h,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_ten_embedded_yaml_layouts() {
        let reg = UiLayoutRegistry::load_embedded();
        for key in [
            "home", "worlds", "loading", "hud", "pause", "saving", "settings", "inventory", "chat", "debug",
        ] {
            let layout = reg.get(key).unwrap_or_else(|| panic!("missing layout {key}"));
            assert_eq!(layout.screen, key);
        }
    }
}
