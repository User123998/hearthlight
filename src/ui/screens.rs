//! Complete cozy YAML/JSON UI screen controller, responsive layout interpreter, chat, and debug HUD.

use crate::engine::budget::ResourceGovernor;
use crate::engine::camera::CameraMode;
use crate::render::quality::GraphicsQuality;
use crate::ui::crafting::{InventoryState, ItemStack, RECIPES};
use crate::ui::layout::{anchor_rect, Align, Justify, NodeKind, Rect, UiLayoutRegistry, UiNode};
use crate::ui::msdf_font::MsdfFont;
use crate::ui::style::{rgba, UiTheme};
use crate::ui::widgets::{
    draw_button, draw_progress_bar, draw_slider, draw_text_input, draw_toggle,
    handle_scroll_view_bar, UiBatchBuilder, UiInputFrame, WidgetState,
};
use crate::vulkan::renderer::{UiDrawBatch, UiVertex};
use crate::win32::VK_RETURN;
use crate::world::storage::{SaveProgress, WorldMeta};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AppScreen {
    Home,
    Worlds,
    LoadingWorld,
    InGame,
    Pause,
    SavingWorld { quit_to_menu: bool },
    Settings { from_pause: bool },
}

#[derive(Clone, Debug)]
pub struct UiSettings {
    pub graphics_quality: GraphicsQuality,
    pub render_distance: i32,
    pub fov_deg: f32,
    pub mouse_sensitivity: f32,
    pub fog_scale: f32,
    pub ui_scale: f32,
    pub camera_mode: CameraMode,
    pub time_speed_idx: usize,
    pub fly_mode: bool,
    pub held_light_on: bool,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            graphics_quality: GraphicsQuality::High,
            render_distance: GraphicsQuality::High.profile().default_render_distance,
            fov_deg: 72.0,
            mouse_sensitivity: 1.0,
            fog_scale: 0.72,
            ui_scale: 1.0,
            camera_mode: CameraMode::FirstPerson,
            time_speed_idx: 1,
            fly_mode: false,
            held_light_on: true,
        }
    }
}

impl UiSettings {
    pub fn time_speed_multiplier(&self) -> f32 {
        match self.time_speed_idx {
            0 => 0.0,
            1 => 1.0,
            2 => 4.0,
            _ => 16.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ChatMessage {
    pub text: String,
    pub age: f32,
    pub is_system: bool,
}

#[derive(Clone, Debug, Default)]
pub struct DebugTelemetry {
    pub pos: [f32; 3],
    pub facing: &'static str,
    pub chunk: (i32, i32),
    pub climate: (f32, u8),
    pub sky_light: u8,
    pub blk_light: u8,
    pub held_lit: bool,
    pub on_ground: bool,
    pub camera_mode: &'static str,
    pub target_name: String,
    pub time_label: String,
    pub hud_status: String,
    pub world_name: String,
    pub swapchain_w: u32,
    pub swapchain_h: u32,
    pub pending_uploads: usize,
}

#[derive(Clone, Debug, Default)]
pub struct UiFrameActions {
    pub load_world_id: Option<String>,
    pub create_world: Option<(String, Option<u64>)>,
    pub delete_world_id: Option<String>,
    pub save_world_requested: bool,
    pub save_and_quit_requested: bool,
    pub finished_quit_to_menu: bool,
    pub exit_requested: bool,
    pub set_time_of_day: Option<f32>,
    pub chat_command: Option<String>,
    pub quality_changed: bool,
    pub copy_clipboard: Option<String>,
}

struct DeferredDropdown {
    id: String,
    rect: Rect,
    options: Vec<String>,
    selected: usize,
    binding: String,
}

pub struct UiSystem {
    pub theme: UiTheme,
    pub font: MsdfFont,
    pub layouts: UiLayoutRegistry,
    pub screen: AppScreen,
    pub settings: UiSettings,
    pub widgets: WidgetState,
    pub inventory: InventoryState,
    pub saved_worlds: Vec<WorldMeta>,
    pub chat_open: bool,
    pub inventory_open: bool,
    pub show_debug: bool,
    pub chat_log: Vec<ChatMessage>,
    pub load_progress: f32,
    pub load_status: String,
    pub active_world_name: String,
    pub save_snapshot: SaveProgress,
    pub verts: Vec<UiVertex>,
    pub indices: Vec<u32>,
    pub batches: Vec<UiDrawBatch>,
}

impl UiSystem {
    pub fn new() -> Self {
        Self {
            theme: UiTheme::load_embedded(),
            font: MsdfFont::load_embedded(),
            layouts: UiLayoutRegistry::load_embedded(),
            screen: AppScreen::Home,
            settings: UiSettings::default(),
            widgets: WidgetState::default(),
            inventory: InventoryState::starter_kit(),
            saved_worlds: Vec::new(),
            chat_open: false,
            inventory_open: false,
            show_debug: false,
            chat_log: vec![ChatMessage {
                text: "Welcome to Hearthlight. Press [T] for chat or /help for commands.".into(),
                age: 0.0,
                is_system: true,
            }],
            load_progress: 0.0,
            load_status: "Preparing world...".into(),
            active_world_name: "New World".into(),
            save_snapshot: SaveProgress::default(),
            verts: Vec::with_capacity(4096),
            indices: Vec::with_capacity(6144),
            batches: Vec::with_capacity(8),
        }
    }

    pub fn captures_mouse(&self) -> bool {
        !matches!(self.screen, AppScreen::InGame) || self.chat_open || self.inventory_open
    }

    pub fn push_chat(&mut self, text: impl Into<String>, is_system: bool) {
        self.chat_log.push(ChatMessage {
            text: text.into(),
            age: 0.0,
            is_system,
        });
        if self.chat_log.len() > 64 {
            let excess = self.chat_log.len() - 64;
            self.chat_log.drain(0..excess);
        }
    }

    pub fn open_chat(&mut self, prefill_slash: bool) {
        self.chat_open = true;
        self.inventory_open = false;
        self.widgets.focused_input = Some("chat_input".to_string());
        let initial = if prefill_slash { "/" } else { "" };
        self.widgets.set_input_text("chat_input", initial.to_string());
    }

    pub fn toggle_inventory(&mut self) {
        self.inventory_open = !self.inventory_open;
        if !self.inventory_open {
            self.inventory.return_craft_grid_to_pack();
        } else {
            self.chat_open = false;
            self.widgets.focused_input = None;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_and_build(
        &mut self,
        win_w: f32,
        win_h: f32,
        dt: f32,
        input: &UiInputFrame<'_>,
        telemetry: &DebugTelemetry,
        gov: &ResourceGovernor,
    ) -> UiFrameActions {
        let mut actions = UiFrameActions::default();
        self.widgets.blink_accum += dt;
        self.widgets.hover_tooltip = None;
        if input.left_released || !input.left_down {
            self.widgets.active_drag = None;
        }
        for msg in &mut self.chat_log {
            msg.age += dt;
        }

        let scale = self.theme.compute_scale(win_w, win_h, self.settings.ui_scale);
        let screen_rect = Rect { x: 0.0, y: 0.0, w: win_w, h: win_h };
        let mut b = UiBatchBuilder::new(win_w, win_h);
        let mut deferred_dd: Option<DeferredDropdown> = None;

        // Prevent clicks/hovers inside an active open Dropdown popup from reaching widgets behind it
        let mut masked_input = input.clone();
        if self.widgets.open_dropdown.is_some() {
            let over_popup = self
                .widgets
                .open_dropdown_rect
                .map_or(false, |r| r.contains(input.mx, input.my));
            let over_header = self
                .widgets
                .open_dropdown_header
                .map_or(false, |r| r.contains(input.mx, input.my));
            if over_popup {
                masked_input.mx = -9999.0;
                masked_input.my = -9999.0;
                masked_input.left_down = false;
                masked_input.left_pressed = false;
                masked_input.left_released = false;
                masked_input.right_pressed = false;
            } else if (input.left_pressed || input.right_pressed) && !over_header {
                // Dismiss open dropdown on outside click without activating underlying controls
                self.widgets.open_dropdown = None;
                self.widgets.open_dropdown_rect = None;
                self.widgets.open_dropdown_header = None;
                masked_input.left_pressed = false;
                masked_input.left_down = false;
                masked_input.right_pressed = false;
            }
        }
        let panel_input = &masked_input;
        let layouts = std::mem::take(&mut self.layouts);

        match self.screen {
            AppScreen::Home => {
                b.push_rect(screen_rect, self.theme.color("backdrop_menu_tint", rgba(24, 17, 11, 108)));
                if let Some(layout) = layouts.get("home") {
                    self.render_node(
                        &mut b,
                        &layout.root,
                        screen_rect,
                        scale,
                        panel_input,
                        telemetry,
                        gov,
                        &mut actions,
                        &mut deferred_dd,
                    );
                }
            }
            AppScreen::Worlds => {
                b.push_rect(screen_rect, self.theme.color("backdrop_scrim", rgba(16, 11, 8, 165)));
                if let Some(layout) = layouts.get("worlds") {
                    self.render_node(
                        &mut b,
                        &layout.root,
                        screen_rect,
                        scale,
                        panel_input,
                        telemetry,
                        gov,
                        &mut actions,
                        &mut deferred_dd,
                    );
                }
                if input.keys_pressed[VK_RETURN] && matches!(self.widgets.focused_input.as_deref(), Some("input_world_name" | "input_world_seed")) {
                    actions.create_world = Some(self.collect_create_world_fields());
                }
            }
            AppScreen::LoadingWorld => {
                b.push_rect(screen_rect, self.theme.color("backdrop_scrim", rgba(16, 11, 8, 185)));
                if let Some(layout) = layouts.get("loading") {
                    self.render_node(
                        &mut b,
                        &layout.root,
                        screen_rect,
                        scale,
                        panel_input,
                        telemetry,
                        gov,
                        &mut actions,
                        &mut deferred_dd,
                    );
                }
            }
            AppScreen::InGame => {
                // Crisp subtle center crosshair when exploring & aiming
                if !self.chat_open && !self.inventory_open && self.settings.camera_mode != CameraMode::ThirdPersonFront {
                    let cx = (win_w * 0.5).round();
                    let cy = (win_h * 0.5).round();
                    let arm = (7.0 * scale).round().max(5.0);
                    let thick = (2.0 * scale).round().max(2.0);
                    b.push_rect(Rect { x: cx - arm, y: cy - thick * 0.5, w: arm * 2.0, h: thick }, rgba(240, 248, 255, 215));
                    b.push_rect(Rect { x: cx - thick * 0.5, y: cy - arm, w: thick, h: arm * 2.0 }, rgba(240, 248, 255, 215));
                }

                if let Some(layout) = layouts.get("hud") {
                    self.render_node(
                        &mut b,
                        &layout.root,
                        screen_rect,
                        scale,
                        panel_input,
                        telemetry,
                        gov,
                        &mut actions,
                        &mut deferred_dd,
                    );
                }

                // Floating fade-out chat lines above left bottom when chat overlay is closed
                if !self.chat_open {
                    self.draw_hud_chat_strip(&mut b, win_h, scale);
                } else if let Some(layout) = layouts.get("chat") {
                    self.render_node(
                        &mut b,
                        &layout.root,
                        screen_rect,
                        scale,
                        panel_input,
                        telemetry,
                        gov,
                        &mut actions,
                        &mut deferred_dd,
                    );
                    if input.keys_pressed[VK_RETURN] {
                        let msg = self.widgets.input_text("chat_input").trim().to_string();
                        if !msg.is_empty() {
                            actions.chat_command = Some(msg);
                        }
                        self.widgets.set_input_text("chat_input", String::new());
                        self.chat_open = false;
                        self.widgets.focused_input = None;
                    }
                }

                if self.inventory_open {
                    b.push_rect(screen_rect, self.theme.color("backdrop_scrim", rgba(16, 11, 8, 145)));
                    if let Some(layout) = layouts.get("inventory") {
                        self.render_node(
                            &mut b,
                            &layout.root,
                            screen_rect,
                            scale,
                            panel_input,
                            telemetry,
                            gov,
                            &mut actions,
                            &mut deferred_dd,
                        );
                    }
                    self.draw_held_cursor_stack(&mut b, panel_input, scale);
                }

                if self.show_debug {
                    if let Some(layout) = layouts.get("debug") {
                        self.render_node(
                            &mut b,
                            &layout.root,
                            screen_rect,
                            scale,
                            panel_input,
                            telemetry,
                            gov,
                            &mut actions,
                            &mut deferred_dd,
                        );
                    }
                    self.draw_debug_frametime_graph(&mut b, scale, gov);
                }
            }
            AppScreen::Pause => {
                b.push_rect(screen_rect, self.theme.color("backdrop_scrim", rgba(16, 11, 8, 170)));
                if let Some(layout) = layouts.get("pause") {
                    self.render_node(
                        &mut b,
                        &layout.root,
                        screen_rect,
                        scale,
                        panel_input,
                        telemetry,
                        gov,
                        &mut actions,
                        &mut deferred_dd,
                    );
                }
            }
            AppScreen::SavingWorld { quit_to_menu } => {
                b.push_rect(screen_rect, self.theme.color("backdrop_scrim", rgba(16, 11, 8, 190)));
                if let Some(layout) = layouts.get("saving") {
                    self.render_node(
                        &mut b,
                        &layout.root,
                        screen_rect,
                        scale,
                        panel_input,
                        telemetry,
                        gov,
                        &mut actions,
                        &mut deferred_dd,
                    );
                }
                if self.save_snapshot.finished {
                    if quit_to_menu {
                        actions.finished_quit_to_menu = true;
                        self.screen = AppScreen::Home;
                    } else {
                        self.screen = AppScreen::Pause;
                    }
                }
            }
            AppScreen::Settings { .. } => {
                b.push_rect(screen_rect, self.theme.color("backdrop_scrim", rgba(16, 11, 8, 175)));
                if let Some(layout) = layouts.get("settings") {
                    self.render_node(
                        &mut b,
                        &layout.root,
                        screen_rect,
                        scale,
                        panel_input,
                        telemetry,
                        gov,
                        &mut actions,
                        &mut deferred_dd,
                    );
                }
            }
        }
        self.layouts = layouts;

        // Render active Dropdown option menu LAST using the raw unmasked `input`
        if let Some(dd) = deferred_dd {
            self.render_dropdown_popup(&mut b, win_h, &dd, input, scale, &mut actions);
        } else {
            self.widgets.open_dropdown_rect = None;
            self.widgets.open_dropdown_header = None;
        }

        if let Some(ref tip) = self.widgets.hover_tooltip {
            let ts = self.theme.typo("small").size * scale;
            let tw = self.font.measure_line(tip, ts) + 14.0 * scale;
            let th = 22.0 * scale;
            let tr = Rect {
                x: (input.mx + 14.0 * scale).min(win_w - tw - 6.0),
                y: (input.my - th - 6.0 * scale).max(6.0),
                w: tw,
                h: th,
            };
            b.push_cozy_panel(tr, self.theme.box_style("pill"), scale, false);
            b.push_label(&self.font, tip, tr, ts, self.theme.color("text_gold", 0xFFF0_BD6B), Align::Center);
        }

        b.finish();
        self.verts = b.verts;
        self.indices = b.indices;
        self.batches = b.batches;
        actions
    }

    fn collect_create_world_fields(&mut self) -> (String, Option<u64>) {
        let name_raw = self.widgets.input_text("input_world_name").trim().to_string();
        let name = if name_raw.is_empty() {
            format!("Hearth Valley {}", self.saved_worlds.len() + 1)
        } else {
            name_raw
        };
        let seed_raw = self.widgets.input_text("input_world_seed").trim().to_string();
        let seed = if seed_raw.is_empty() {
            None
        } else if let Ok(num) = seed_raw.parse::<u64>() {
            Some(num)
        } else {
            // Stable FNV-1a string hash for text seeds
            let mut h = 0xcbf2_9ce4_8422_2325u64;
            for byte in seed_raw.as_bytes() {
                h ^= *byte as u64;
                h = h.wrapping_mul(0x1000_0000_01b3);
            }
            Some(h)
        };
        (name, seed)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_node(
        &mut self,
        b: &mut UiBatchBuilder,
        node: &UiNode,
        parent: Rect,
        scale: f32,
        input: &UiInputFrame<'_>,
        telemetry: &DebugTelemetry,
        gov: &ResourceGovernor,
        actions: &mut UiFrameActions,
        deferred_dd: &mut Option<DeferredDropdown>,
    ) {
        let w = node.width.map(|v| (v * scale).min(parent.w)).unwrap_or(parent.w);
        let h = if let Some(explicit_h) = node.height {
            (explicit_h * scale).min(parent.h)
        } else if node.anchor == crate::ui::layout::Anchor::Fill {
            parent.h
        } else {
            self.measure_node_height(node, w, scale, telemetry, gov).min(parent.h)
        };
        let r = anchor_rect(parent, w, h, node.anchor, node.margin, scale);

        match &node.kind {
            NodeKind::Panel => {
                if !node.style.is_empty() {
                    let st = self.theme.box_style(&node.style);
                    b.push_cozy_panel(r, st, scale, node.style == "card");
                    let pad = st.padding * scale;
                    let inner = r.inset(pad);
                    b.push_clip(r.inset((st.border_width * scale).max(1.0)));
                    for c in &node.children {
                        self.render_node(b, c, inner, scale, input, telemetry, gov, actions, deferred_dd);
                    }
                    b.pop_clip();
                } else {
                    for c in &node.children {
                        self.render_node(b, c, r, scale, input, telemetry, gov, actions, deferred_dd);
                    }
                }
            }
            NodeKind::VStack => {
                let mut y = r.y;
                let gap = node.gap * scale;
                for c in &node.children {
                    let cw = c.width.map(|v| (v * scale).min(r.w)).unwrap_or(r.w);
                    let ch = self.measure_node_height(c, cw, scale, telemetry, gov);
                    let cx = match node.align {
                        Align::Center => r.x + (r.w - cw) * 0.5,
                        Align::End => r.x + r.w - cw,
                        Align::Start => r.x,
                    };
                    let cr = Rect { x: cx, y, w: cw, h: ch };
                    self.render_node(b, c, cr, scale, input, telemetry, gov, actions, deferred_dd);
                    y += ch + gap;
                }
            }
            NodeKind::HStack => {
                let gap = node.gap * scale;
                if node.justify == Justify::SpaceBetween && node.children.len() == 2 {
                    let c0 = &node.children[0];
                    let c1 = &node.children[1];
                    let w1 = self.measure_node_width(c1, scale, telemetry, gov).min((r.w - gap).max(20.0) * 0.62);
                    let w0 = c0
                        .width
                        .map(|v| (v * scale).min((r.w - w1 - gap).max(20.0)))
                        .unwrap_or_else(|| (r.w - w1 - gap).max(20.0));
                    let h0 = self.measure_node_height(c0, w0, scale, telemetry, gov).min(r.h);
                    let h1 = self.measure_node_height(c1, w1, scale, telemetry, gov).min(r.h);
                    let y0 = if node.align == Align::Center { r.y + (r.h - h0) * 0.5 } else { r.y };
                    let y1 = if node.align == Align::Center { r.y + (r.h - h1) * 0.5 } else { r.y };
                    self.render_node(b, c0, Rect { x: r.x, y: y0, w: w0, h: h0 }, scale, input, telemetry, gov, actions, deferred_dd);
                    self.render_node(b, c1, Rect { x: r.x + r.w - w1, y: y1, w: w1, h: h1 }, scale, input, telemetry, gov, actions, deferred_dd);
                } else {
                    let total_gaps = gap * node.children.len().saturating_sub(1) as f32;
                    let avail = (r.w - total_gaps).max(0.0);
                    let mut widths: Vec<f32> = node
                        .children
                        .iter()
                        .map(|c| self.measure_node_width(c, scale, telemetry, gov))
                        .collect();
                    let sum_w: f32 = widths.iter().sum();
                    if sum_w > avail && sum_w > 1e-3 {
                        let k = avail / sum_w;
                        for wv in &mut widths {
                            *wv *= k;
                        }
                    }
                    let mut x = r.x;
                    for (c, cw) in node.children.iter().zip(widths) {
                        let ch = self.measure_node_height(c, cw, scale, telemetry, gov).min(r.h);
                        let cy = if node.align == Align::Center { r.y + (r.h - ch) * 0.5 } else { r.y };
                        self.render_node(b, c, Rect { x, y: cy, w: cw, h: ch }, scale, input, telemetry, gov, actions, deferred_dd);
                        x += cw + gap;
                    }
                }
            }
            NodeKind::ScrollView { dynamic_source } => {
                let view_r = r;
                let inner_w = (view_r.w - 16.0 * scale).max(40.0);
                let scroll_y = *self.widgets.scrolls.get(&node.id).unwrap_or(&0.0);
                b.push_clip(view_r);

                let content_h = if let Some(src_name) = dynamic_source {
                    match src_name.as_str() {
                        "saved_worlds" => self.render_saved_worlds_list(b, view_r, inner_w, scroll_y, scale, input, actions),
                        "crafting_recipes" => self.render_recipe_book(b, view_r, inner_w, scroll_y, scale, input),
                        "chat_messages" => self.render_chat_messages(b, view_r, inner_w, scroll_y, scale),
                        _ => 0.0,
                    }
                } else {
                    let gap = node.gap * scale;
                    let mut y = view_r.y + 4.0 * scale - scroll_y;
                    let mut total_h = 4.0 * scale;
                    for c in &node.children {
                        let ch = self.measure_node_height(c, inner_w, scale, telemetry, gov);
                        let cr = Rect { x: view_r.x + 2.0 * scale, y, w: inner_w, h: ch };
                        self.render_node(b, c, cr, scale, input, telemetry, gov, actions, deferred_dd);
                        y += ch + gap;
                        total_h += ch + gap;
                    }
                    total_h + 6.0 * scale
                };

                b.pop_clip();
                handle_scroll_view_bar(b, &self.theme, &mut self.widgets, input, &node.id, view_r, content_h, scale);
            }
            NodeKind::Grid { cols, rows, slot_size, binding } => {
                self.render_slot_grid(b, r, *cols, *rows, *slot_size, binding, scale, input);
            }
            NodeKind::Label { text, typography } => {
                let resolved = self.resolve_binding_text(text, telemetry, gov);
                let ts = self.theme.typo(typography);
                b.push_label_fit(&self.font, &resolved, r, ts.size * scale, ts.color, node.align);
            }
            NodeKind::Text { text, typography } => {
                let resolved = self.resolve_binding_text(text, telemetry, gov);
                let ts = self.theme.typo(typography);
                b.push_wrapped_text(&self.font, &resolved, r, ts.size * scale, ts.color, node.align);
            }
            NodeKind::Button { label, action, variant } => {
                if draw_button(b, &self.theme, &self.font, input, r, label, variant, scale) {
                    self.handle_action(action, actions);
                }
            }
            NodeKind::Slider { label, binding, min, max, step } => {
                let mut cur = self.get_slider_val(binding);
                if draw_slider(b, &self.theme, &self.font, &mut self.widgets, input, &node.id, r, label, &mut cur, *min, *max, *step, scale) {
                    self.set_slider_val(binding, cur);
                }
            }
            NodeKind::Dropdown { label, binding, options } => {
                self.render_dropdown_button(b, r, &node.id, label, binding, options, scale, input, deferred_dd);
            }
            NodeKind::Toggle { label, binding } => {
                let mut cur = match binding.as_str() {
                    "fly_mode" => self.settings.fly_mode,
                    "held_light" => self.settings.held_light_on,
                    _ => false,
                };
                if draw_toggle(b, &self.theme, &self.font, input, r, label, &mut cur, scale) {
                    match binding.as_str() {
                        "fly_mode" => self.settings.fly_mode = cur,
                        "held_light" => self.settings.held_light_on = cur,
                        _ => {}
                    }
                }
            }
            NodeKind::Input { placeholder, max_len } => {
                if let Some(copy_txt) = draw_text_input(b, &self.theme, &self.font, &mut self.widgets, input, &node.id, r, placeholder, *max_len, scale) {
                    actions.copy_clipboard = Some(copy_txt);
                }
            }
            NodeKind::ProgressBar { binding } => {
                let frac = match binding.as_str() {
                    "world_load_progress" => self.load_progress,
                    "world_save_progress" => {
                        let tot = self.save_snapshot.total.max(1) as f32;
                        (self.save_snapshot.saved as f32 / tot).clamp(0.0, 1.0)
                    }
                    _ => 0.0,
                };
                draw_progress_bar(b, &self.theme, &self.font, r, frac, scale);
            }
            NodeKind::Spacer => {}
            NodeKind::Divider => {
                b.push_rect(
                    Rect { x: r.x + 12.0 * scale, y: r.y + r.h * 0.5, w: (r.w - 24.0 * scale).max(0.0), h: 1.5 },
                    self.theme.color("border_subtle", rgba(69, 52, 39, 255)),
                );
            }
        }
    }

    fn measure_node_width(&self, node: &UiNode, scale: f32, telemetry: &DebugTelemetry, gov: &ResourceGovernor) -> f32 {
        if let Some(w) = node.width {
            return w * scale;
        }
        match &node.kind {
            NodeKind::Label { text, typography } => {
                let resolved = self.resolve_binding_text(text, telemetry, gov);
                let ts = self.theme.typo(typography).size * scale;
                (self.font.measure_line(&resolved, ts) + 12.0 * scale).max(24.0 * scale)
            }
            NodeKind::Button { label, .. } => {
                let ts = self.theme.typo("body").size * scale;
                (self.font.measure_line(label, ts) + 28.0 * scale).max(76.0 * scale)
            }
            NodeKind::Grid { cols, slot_size, .. } => {
                ((*cols as f32) * (slot_size + 4.0) - 4.0).max(24.0) * scale
            }
            NodeKind::VStack => node
                .children
                .iter()
                .map(|c| self.measure_node_width(c, scale, telemetry, gov))
                .fold(80.0 * scale, f32::max),
            NodeKind::HStack => {
                let gaps = node.gap * scale * node.children.len().saturating_sub(1) as f32;
                let sum: f32 = node.children.iter().map(|c| self.measure_node_width(c, scale, telemetry, gov)).sum();
                (sum + gaps).max(80.0 * scale)
            }
            NodeKind::Panel => {
                let pad = if node.style.is_empty() {
                    0.0
                } else {
                    self.theme.box_style(&node.style).padding * 2.0 * scale
                };
                let max_c = node
                    .children
                    .iter()
                    .map(|c| self.measure_node_width(c, scale, telemetry, gov))
                    .fold(80.0 * scale, f32::max);
                max_c + pad
            }
            NodeKind::Input { .. } => 180.0 * scale,
            _ => 120.0 * scale,
        }
    }

    fn measure_node_height(&self, node: &UiNode, avail_w: f32, scale: f32, telemetry: &DebugTelemetry, gov: &ResourceGovernor) -> f32 {
        if let Some(h) = node.height {
            return h * scale;
        }
        match &node.kind {
            NodeKind::Label { typography, .. } => (self.theme.typo(typography).size * 1.4 * scale).max(20.0 * scale),
            NodeKind::Text { text, typography } => {
                let resolved = self.resolve_binding_text(text, telemetry, gov);
                let ts = self.theme.typo(typography).size * scale;
                let lines = self.font.wrap_lines(&resolved, ts, avail_w.max(24.0)).len();
                lines as f32 * self.font.line_height * ts + 4.0 * scale
            }
            NodeKind::Button { variant, .. } => self.theme.button_style(variant).height * scale,
            NodeKind::Slider { .. } => 44.0 * scale,
            NodeKind::Dropdown { .. } | NodeKind::Toggle { .. } => 36.0 * scale,
            NodeKind::Input { .. } => 34.0 * scale,
            NodeKind::ProgressBar { .. } => 24.0 * scale,
            NodeKind::Grid { rows, slot_size, .. } => (*rows as f32) * (slot_size + 4.0) * scale,
            NodeKind::VStack => {
                let mut sum = 0.0f32;
                for (i, c) in node.children.iter().enumerate() {
                    if i > 0 {
                        sum += node.gap * scale;
                    }
                    let cw = c.width.map(|v| (v * scale).min(avail_w)).unwrap_or(avail_w);
                    sum += self.measure_node_height(c, cw, scale, telemetry, gov);
                }
                sum
            }
            NodeKind::HStack => node
                .children
                .iter()
                .map(|c| {
                    let cw = c.width.map(|v| (v * scale).min(avail_w)).unwrap_or(avail_w);
                    self.measure_node_height(c, cw, scale, telemetry, gov)
                })
                .fold(32.0 * scale, f32::max),
            _ => 32.0 * scale,
        }
    }

    fn resolve_binding_text(&self, template: &str, telemetry: &DebugTelemetry, gov: &ResourceGovernor) -> String {
        match template {
            "{world_name}" => self.active_world_name.clone(),
            "{load_status}" => self.load_status.clone(),
            "{save_status}" => {
                if self.save_snapshot.status.is_empty() {
                    "Writing world regions...".into()
                } else {
                    self.save_snapshot.status.clone()
                }
            }
            "{hud_status}" => telemetry.hud_status.clone(),
            "{target_block}" => telemetry.target_name.clone(),
            "{held_name}" => {
                let b = self.inventory.held_block();
                if b.held_light_spec().is_some() && self.settings.held_light_on {
                    format!("{} [Lit]", b.name())
                } else {
                    b.name().to_string()
                }
            }
            "{debug_left}" => format!(
                "World: {} [F3]\nFPS: {:.0} ({:.2} ms avg)\nXYZ: {:.1}  {:.1}  {:.1}\nChunk: ({}, {})  Dir: {}\nSkyLight: {}/15  BlkLight: {}/15  Torch: {}\nClimate: {:.1} C  Rain: {}%\nMode: {}  Camera: {}",
                telemetry.world_name,
                gov.avg_fps(),
                gov.avg_ms(),
                telemetry.pos[0],
                telemetry.pos[1],
                telemetry.pos[2],
                telemetry.chunk.0,
                telemetry.chunk.1,
                telemetry.facing,
                telemetry.sky_light,
                telemetry.blk_light,
                if telemetry.held_lit { "Lit" } else { "Off" },
                telemetry.climate.0,
                telemetry.climate.1,
                if self.settings.fly_mode { "Fly" } else if telemetry.on_ground { "Walk" } else { "Air" },
                telemetry.camera_mode,
            ),
            "{debug_right}" => format!(
                "Hardware & Streaming\nPreset: {}  Render Dist: {} ch\nViewport: {}x{}\nSections: {} vis / {} res\nVRAM: {:.1} / {:.1} MiB ({} slabs)\nChunk RAM: ~{:.1} MiB ({} reg)\nWorkers: {} Gen + {} Mesh\nUpload Queue: {} pending\nTime: {}",
                self.settings.graphics_quality.label(),
                self.settings.render_distance,
                telemetry.swapchain_w,
                telemetry.swapchain_h,
                gov.visible_sections,
                gov.active_sections,
                gov.vram_used_mib(),
                gov.vram_capacity_mib(),
                gov.vram_slabs,
                gov.estimated_chunk_ram_mib(),
                gov.cached_regions,
                gov.gen_workers,
                gov.mesh_workers,
                telemetry.pending_uploads,
                telemetry.time_label,
            ),
            other => other.to_string(),
        }
    }

    fn handle_action(&mut self, action: &str, actions: &mut UiFrameActions) {
        match action {
            "open_worlds" => self.screen = AppScreen::Worlds,
            "open_settings" => {
                let from_pause = matches!(self.screen, AppScreen::Pause);
                self.screen = AppScreen::Settings { from_pause };
            }
            "close_settings" => {
                if let AppScreen::Settings { from_pause } = self.screen {
                    self.screen = if from_pause { AppScreen::Pause } else { AppScreen::Home };
                } else {
                    self.screen = AppScreen::Home;
                }
            }
            "back_home" => self.screen = AppScreen::Home,
            "exit_app" => actions.exit_requested = true,
            "create_world" => actions.create_world = Some(self.collect_create_world_fields()),
            "resume_game" => self.screen = AppScreen::InGame,
            "save_world" => {
                actions.save_world_requested = true;
                self.screen = AppScreen::SavingWorld { quit_to_menu: false };
            }
            "quit_to_menu" => {
                actions.save_and_quit_requested = true;
                self.screen = AppScreen::SavingWorld { quit_to_menu: true };
            }
            "close_inventory" => {
                self.inventory_open = false;
                self.inventory.return_craft_grid_to_pack();
            }
            "send_chat" => {
                let msg = self.widgets.input_text("chat_input").trim().to_string();
                if !msg.is_empty() {
                    actions.chat_command = Some(msg);
                }
                self.widgets.set_input_text("chat_input", String::new());
                self.chat_open = false;
                self.widgets.focused_input = None;
            }
            "preset_dawn" => actions.set_time_of_day = Some(0.24),
            "preset_morning" => actions.set_time_of_day = Some(0.36),
            "preset_noon" => actions.set_time_of_day = Some(0.50),
            "preset_golden" => actions.set_time_of_day = Some(0.71),
            "preset_dusk" => actions.set_time_of_day = Some(0.77),
            "preset_midnight" => actions.set_time_of_day = Some(0.02),
            _ => {}
        }
    }

    fn get_slider_val(&self, binding: &str) -> f32 {
        match binding {
            "render_distance" => self.settings.render_distance as f32,
            "fov_deg" => self.settings.fov_deg,
            "mouse_sens" => self.settings.mouse_sensitivity,
            "fog_scale" => self.settings.fog_scale,
            "ui_scale" => self.settings.ui_scale,
            _ => 0.0,
        }
    }

    fn set_slider_val(&mut self, binding: &str, val: f32) {
        match binding {
            "render_distance" => self.settings.render_distance = val.round().clamp(4.0, 64.0) as i32,
            "fov_deg" => self.settings.fov_deg = val.clamp(55.0, 105.0),
            "mouse_sens" => self.settings.mouse_sensitivity = val.clamp(0.2, 2.5),
            "fog_scale" => self.settings.fog_scale = val.clamp(0.2, 2.0),
            "ui_scale" => self.settings.ui_scale = val.clamp(0.75, 1.5),
            _ => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_dropdown_button(
        &mut self,
        b: &mut UiBatchBuilder,
        r: Rect,
        id: &str,
        label: &str,
        binding: &str,
        options: &[String],
        scale: f32,
        input: &UiInputFrame<'_>,
        deferred_dd: &mut Option<DeferredDropdown>,
    ) {
        let selected = match binding {
            "graphics_quality" => self.settings.graphics_quality.as_index(),
            "camera_mode" => self.settings.camera_mode.as_index(),
            "time_speed" => self.settings.time_speed_idx,
            _ => 0,
        };
        let ts = self.theme.typo("caption").size * scale;
        b.push_label(
            &self.font,
            label,
            Rect { x: r.x + 4.0 * scale, y: r.y, w: r.w * 0.50, h: r.h },
            ts,
            self.theme.color("text_primary", rgba(245, 234, 216, 255)),
            Align::Start,
        );
        let box_r = Rect {
            x: r.x + r.w * 0.52,
            y: r.y + 2.0 * scale,
            w: (r.w * 0.48 - 4.0 * scale).max(60.0),
            h: (r.h - 4.0 * scale).max(22.0),
        };
        let hover = box_r.contains(input.mx, input.my) && b.active_clip().contains(input.mx, input.my);
        let is_open = self.widgets.open_dropdown.as_deref() == Some(id);
        b.push_rect(box_r, self.theme.color("panel_inset", rgba(22, 17, 13, 236)));
        b.push_border(
            box_r,
            1.5,
            if is_open || hover {
                self.theme.color("border_brass", rgba(201, 151, 76, 255))
            } else {
                self.theme.color("border_wood", rgba(107, 80, 54, 255))
            },
        );
        let sel_txt = options.get(selected).map(String::as_str).unwrap_or("");
        b.push_label_fit(
            &self.font,
            &format!("{sel_txt}  v"),
            box_r.inset(6.0 * scale),
            ts,
            self.theme.color("text_gold", rgba(240, 189, 107, 255)),
            Align::Center,
        );
        if hover && input.left_pressed {
            self.widgets.open_dropdown = if is_open { None } else { Some(id.to_string()) };
        }
        if self.widgets.open_dropdown.as_deref() == Some(id) {
            self.widgets.open_dropdown_header = Some(box_r);
            *deferred_dd = Some(DeferredDropdown {
                id: id.to_string(),
                rect: box_r,
                options: options.to_vec(),
                selected,
                binding: binding.to_string(),
            });
        }
    }

    fn render_dropdown_popup(
        &mut self,
        b: &mut UiBatchBuilder,
        win_h: f32,
        dd: &DeferredDropdown,
        input: &UiInputFrame<'_>,
        scale: f32,
        actions: &mut UiFrameActions,
    ) {
        let row_h = 30.0 * scale;
        let pop_h = row_h * dd.options.len() as f32 + 4.0 * scale;
        let pop_y = if dd.rect.y + dd.rect.h + pop_h + 6.0 <= win_h {
            dd.rect.y + dd.rect.h + 2.0
        } else {
            (dd.rect.y - pop_h - 2.0).max(4.0)
        };
        let pop_r = Rect {
            x: dd.rect.x,
            y: pop_y,
            w: dd.rect.w,
            h: pop_h,
        };
        self.widgets.open_dropdown_rect = Some(pop_r);
        b.push_cozy_panel(pop_r, self.theme.box_style("card"), scale, true);
        let ts = self.theme.typo("caption").size * scale;
        for (i, opt) in dd.options.iter().enumerate() {
            let opt_r = Rect {
                x: pop_r.x + 2.0 * scale,
                y: pop_r.y + 2.0 * scale + i as f32 * row_h,
                w: pop_r.w - 4.0 * scale,
                h: row_h,
            };
            let hover = opt_r.contains(input.mx, input.my);
            if hover {
                b.push_rect(opt_r, self.theme.color("slot_selected", rgba(66, 51, 34, 242)));
            } else if i == dd.selected {
                b.push_rect(opt_r, self.theme.color("panel_elevated", rgba(44, 34, 26, 240)));
            }
            b.push_label_fit(
                &self.font,
                opt,
                opt_r.inset(6.0 * scale),
                ts,
                if i == dd.selected {
                    self.theme.color("text_gold", rgba(240, 189, 107, 255))
                } else {
                    self.theme.color("text_primary", rgba(245, 234, 216, 255))
                },
                Align::Center,
            );
            if hover && input.left_pressed {
                match dd.binding.as_str() {
                    "graphics_quality" => {
                        let q = GraphicsQuality::from_index(i);
                        self.settings.graphics_quality = q;
                        self.settings.render_distance = q.profile().default_render_distance;
                        actions.quality_changed = true;
                    }
                    "camera_mode" => self.settings.camera_mode = CameraMode::from_index(i),
                    "time_speed" => self.settings.time_speed_idx = i,
                    _ => {}
                }
                self.widgets.open_dropdown = None;
                self.widgets.open_dropdown_rect = None;
                self.widgets.open_dropdown_header = None;
            }
        }
    }

    fn render_saved_worlds_list(
        &mut self,
        b: &mut UiBatchBuilder,
        view_r: Rect,
        inner_w: f32,
        scroll_y: f32,
        scale: f32,
        input: &UiInputFrame<'_>,
        actions: &mut UiFrameActions,
    ) -> f32 {
        let mut y = view_r.y + 4.0 * scale - scroll_y;
        if self.saved_worlds.is_empty() {
            let msg_r = Rect { x: view_r.x, y: view_r.y + 40.0 * scale, w: inner_w, h: 40.0 * scale };
            b.push_label(
                &self.font,
                "No saved worlds yet. Enter a name above and click Create & Play!",
                msg_r,
                self.theme.typo("caption").size * scale,
                self.theme.color("text_secondary", rgba(203, 182, 155, 255)),
                Align::Center,
            );
            return 100.0 * scale;
        }
        let row_h = 66.0 * scale;
        let gap = 8.0 * scale;
        let worlds_snap = self.saved_worlds.clone();
        for w in &worlds_snap {
            let row_r = Rect { x: view_r.x + 2.0 * scale, y, w: inner_w, h: row_h };
            b.push_cozy_panel(row_r, self.theme.box_style("card_inset"), scale, false);
            let title_r = Rect { x: row_r.x + 12.0 * scale, y: row_r.y + 6.0 * scale, w: (row_r.w - 306.0 * scale).max(60.0), h: 24.0 * scale };
            let sub_r = Rect { x: row_r.x + 12.0 * scale, y: row_r.y + 32.0 * scale, w: (row_r.w - 306.0 * scale).max(60.0), h: 20.0 * scale };
            b.push_label_fit(
                &self.font,
                &w.name,
                title_r,
                self.theme.typo("subheading").size * scale,
                self.theme.color("text_gold", rgba(240, 189, 107, 255)),
                Align::Start,
            );
            let sub = format!("Seed: {}   |   Chunks: {}", w.seed, w.saved_chunks);
            b.push_label_fit(
                &self.font,
                &sub,
                sub_r,
                self.theme.typo("small").size * scale,
                self.theme.color("text_secondary", rgba(203, 182, 155, 255)),
                Align::Start,
            );

            let copy_r = Rect { x: row_r.x + row_r.w - 284.0 * scale, y: row_r.y + 13.0 * scale, w: 94.0 * scale, h: 38.0 * scale };
            let play_r = Rect { x: row_r.x + row_r.w - 182.0 * scale, y: row_r.y + 13.0 * scale, w: 84.0 * scale, h: 38.0 * scale };
            let del_r = Rect { x: row_r.x + row_r.w - 90.0 * scale, y: row_r.y + 13.0 * scale, w: 80.0 * scale, h: 38.0 * scale };
            if draw_button(b, &self.theme, &self.font, input, copy_r, "Copy Seed", "secondary", scale) {
                actions.copy_clipboard = Some(w.seed.to_string());
                self.widgets.set_input_text("input_world_seed", w.seed.to_string());
            }
            if draw_button(b, &self.theme, &self.font, input, play_r, "Play", "primary", scale) {
                actions.load_world_id = Some(w.id.clone());
            }
            if draw_button(b, &self.theme, &self.font, input, del_r, "Delete", "danger", scale) {
                actions.delete_world_id = Some(w.id.clone());
            }
            y += row_h + gap;
        }
        worlds_snap.len() as f32 * (row_h + gap) + 8.0 * scale
    }

    fn render_recipe_book(
        &mut self,
        b: &mut UiBatchBuilder,
        view_r: Rect,
        inner_w: f32,
        scroll_y: f32,
        scale: f32,
        input: &UiInputFrame<'_>,
    ) -> f32 {
        let mut y = view_r.y + 2.0 * scale - scroll_y;
        let row_h = 38.0 * scale;
        let gap = 5.0 * scale;
        let ts = self.theme.typo("small").size * scale;
        for (idx, rec) in RECIPES.iter().enumerate() {
            let row_r = Rect { x: view_r.x + 2.0 * scale, y, w: inner_w, h: row_h };
            if row_r.y + row_r.h < view_r.y || row_r.y > view_r.y + view_r.h {
                y += row_h + gap;
                continue;
            }
            let hover = row_r.contains(input.mx, input.my) && b.active_clip().contains(input.mx, input.my);
            b.push_rect(
                row_r,
                if hover {
                    self.theme.color("slot_selected", rgba(66, 51, 34, 242))
                } else {
                    self.theme.color("slot_bg", rgba(27, 21, 16, 235))
                },
            );
            b.push_border(
                row_r,
                1.0,
                if hover {
                    self.theme.color("border_brass", rgba(201, 151, 76, 255))
                } else {
                    self.theme.color("border_subtle", rgba(69, 52, 39, 255))
                },
            );
            let ico_r = Rect { x: row_r.x + 6.0 * scale, y: row_r.y + 5.0 * scale, w: 28.0 * scale, h: 28.0 * scale };
            b.push_item_icon(ico_r, rec.output.block, 0xFFFF_FFFF);
            b.push_label(
                &self.font,
                rec.name,
                Rect { x: row_r.x + 40.0 * scale, y: row_r.y, w: row_r.w - 46.0 * scale, h: row_r.h },
                ts,
                self.theme.color("text_primary", rgba(245, 234, 216, 255)),
                Align::Start,
            );
            if hover {
                self.widgets.hover_tooltip = Some("Click to load ingredients from satchel".into());
                if input.left_pressed {
                    self.inventory.try_populate_recipe(idx);
                }
            }
            y += row_h + gap;
        }
        RECIPES.len() as f32 * (row_h + gap) + 6.0 * scale
    }

    fn render_chat_messages(
        &self,
        b: &mut UiBatchBuilder,
        view_r: Rect,
        inner_w: f32,
        scroll_y: f32,
        scale: f32,
    ) -> f32 {
        let ts = self.theme.typo("small").size * scale;
        let mut y = view_r.y + 4.0 * scale - scroll_y;
        let mut total = 6.0 * scale;
        for msg in &self.chat_log {
            let col = if msg.is_system {
                self.theme.color("text_gold", rgba(240, 189, 107, 255))
            } else {
                self.theme.color("text_primary", rgba(245, 234, 216, 255))
            };
            let used = b.push_wrapped_text(
                &self.font,
                &msg.text,
                Rect { x: view_r.x + 6.0 * scale, y, w: inner_w - 8.0 * scale, h: 200.0 },
                ts,
                col,
                Align::Start,
            );
            y += used + 3.0 * scale;
            total += used + 3.0 * scale;
        }
        total
    }

    fn draw_hud_chat_strip(&self, b: &mut UiBatchBuilder, win_h: f32, scale: f32) {
        let recent: Vec<&ChatMessage> = self.chat_log.iter().rev().filter(|m| m.age < 7.5).take(5).collect();
        if recent.is_empty() {
            return;
        }
        let w = 480.0 * scale;
        let row_h = 20.0 * scale;
        let h = recent.len() as f32 * row_h + 10.0 * scale;
        let r = Rect { x: 14.0 * scale, y: win_h - 108.0 * scale - h, w, h };
        b.push_rect(r, self.theme.color("chat_bg", rgba(22, 16, 12, 185)));
        let ts = self.theme.typo("small").size * scale;
        let mut y = r.y + 5.0 * scale;
        for msg in recent.into_iter().rev() {
            let alpha = ((1.0 - ((msg.age - 5.5) / 2.0).clamp(0.0, 1.0)) * 255.0) as u32;
            let base_col = if msg.is_system {
                self.theme.color("text_gold", rgba(240, 189, 107, 255))
            } else {
                self.theme.color("text_primary", rgba(245, 234, 216, 255))
            };
            let faded = (base_col & 0x00FF_FFFF) | (alpha << 24);
            b.push_label_fit(&self.font, &msg.text, Rect { x: r.x + 8.0 * scale, y, w: r.w - 16.0 * scale, h: row_h }, ts, faded, Align::Start);
            y += row_h;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_slot_grid(
        &mut self,
        b: &mut UiBatchBuilder,
        r: Rect,
        cols: usize,
        rows: usize,
        slot_dp: f32,
        binding: &str,
        scale: f32,
        input: &UiInputFrame<'_>,
    ) {
        let step = (slot_dp + 4.0) * scale;
        let slot_px = slot_dp * scale;
        let total_w = cols as f32 * step - 4.0 * scale;
        let origin_x = r.x + ((r.w - total_w) * 0.5).max(0.0);

        for row in 0..rows {
            for col in 0..cols {
                let idx = row * cols + col;
                let sr = Rect {
                    x: origin_x + col as f32 * step,
                    y: r.y + row as f32 * step,
                    w: slot_px,
                    h: slot_px,
                };
                let is_hotbar_sel = binding == "hotbar" && idx == self.inventory.selected_hotbar;
                let hover = self.inventory_open && sr.contains(input.mx, input.my);
                let bg = if is_hotbar_sel {
                    self.theme.color("slot_selected", rgba(66, 51, 34, 242))
                } else if hover {
                    self.theme.color("slot_hover", rgba(47, 37, 28, 235))
                } else {
                    self.theme.color("slot_bg", rgba(27, 21, 16, 235))
                };
                b.push_rect(sr, bg);
                b.push_border(
                    sr,
                    if is_hotbar_sel { (2.5 * scale).max(2.0) } else { 1.2 },
                    if is_hotbar_sel || hover {
                        self.theme.color("border_brass", rgba(201, 151, 76, 255))
                    } else {
                        self.theme.color("border_wood", rgba(107, 80, 54, 255))
                    },
                );

                let stack = match binding {
                    "hotbar" => self.inventory.slots.get(idx).copied().unwrap_or(ItemStack::EMPTY),
                    "backpack" => self.inventory.slots.get(9 + idx).copied().unwrap_or(ItemStack::EMPTY),
                    "craft_input" => self.inventory.craft_input.get(idx).copied().unwrap_or(ItemStack::EMPTY),
                    "craft_output" => self.inventory.matched_recipe().map_or(ItemStack::EMPTY, |m| m.output),
                    _ => ItemStack::EMPTY,
                };

                if !stack.is_empty() {
                    let ico = sr.inset(6.0 * scale);
                    b.push_item_icon(ico, stack.block, 0xFFFF_FFFF);
                    if stack.count > 1 {
                        let cnt_s = format!("{}", stack.count);
                        b.push_label(
                            &self.font,
                            &cnt_s,
                            Rect {
                                x: sr.x + 2.0 * scale,
                                y: sr.y + sr.h - 16.0 * scale,
                                w: sr.w - 6.0 * scale,
                                h: 14.0 * scale,
                            },
                            11.5 * scale,
                            self.theme.color("text_primary", rgba(245, 234, 216, 255)),
                            Align::End,
                        );
                    }
                    if hover {
                        self.widgets.hover_tooltip = Some(stack.block_id().name().to_string());
                    }
                }

                if hover && (input.left_pressed || input.right_pressed) {
                    let rc = input.right_pressed;
                    match binding {
                        "hotbar" if idx < 9 => InventoryState::click_slot_in_slice(
                            &mut self.inventory.cursor,
                            &mut self.inventory.slots[idx],
                            rc,
                        ),
                        "backpack" if 9 + idx < 36 => InventoryState::click_slot_in_slice(
                            &mut self.inventory.cursor,
                            &mut self.inventory.slots[9 + idx],
                            rc,
                        ),
                        "craft_input" if idx < 9 => InventoryState::click_slot_in_slice(
                            &mut self.inventory.cursor,
                            &mut self.inventory.craft_input[idx],
                            rc,
                        ),
                        "craft_output" => {
                            self.inventory.take_crafted_output();
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn draw_held_cursor_stack(&self, b: &mut UiBatchBuilder, input: &UiInputFrame<'_>, scale: f32) {
        if self.inventory.cursor.is_empty() {
            return;
        }
        let sz = 36.0 * scale;
        let r = Rect { x: input.mx - sz * 0.5, y: input.my - sz * 0.5, w: sz, h: sz };
        b.push_item_icon(r, self.inventory.cursor.block, 0xFFFF_FFFF);
        if self.inventory.cursor.count > 1 {
            b.push_label(
                &self.font,
                &format!("{}", self.inventory.cursor.count),
                Rect { x: r.x, y: r.y + r.h - 14.0 * scale, w: r.w, h: 14.0 * scale },
                12.0 * scale,
                self.theme.color("text_gold", rgba(240, 189, 107, 255)),
                Align::End,
            );
        }
    }

    fn draw_debug_frametime_graph(&self, b: &mut UiBatchBuilder, scale: f32, gov: &ResourceGovernor) {
        let r = Rect {
            x: 24.0 * scale,
            y: (84.0 + 190.0) * scale,
            w: 400.0 * scale,
            h: 44.0 * scale,
        };
        b.push_rect(r, self.theme.color("track_bg", rgba(20, 15, 12, 220)));
        let n = gov.frame_ms.len();
        let bw = r.w / n as f32;
        for (i, &ms) in gov.frame_ms.iter().enumerate() {
            let frac = (ms / 33.3).clamp(0.05, 1.0);
            let bh = r.h * frac;
            let col = if ms > 22.0 {
                rgba(227, 123, 107, 235)
            } else if ms > 17.0 {
                rgba(221, 165, 78, 235)
            } else {
                rgba(127, 169, 108, 235)
            };
            b.push_rect(
                Rect { x: r.x + i as f32 * bw, y: r.y + r.h - bh, w: (bw - 1.0).max(1.0), h: bh },
                col,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idle_keys() -> [bool; 256] {
        [false; 256]
    }

    fn base_input(keys: &[bool; 256]) -> UiInputFrame<'_> {
        UiInputFrame {
            mx: 0.0,
            my: 0.0,
            left_down: false,
            left_pressed: false,
            left_released: false,
            right_pressed: false,
            wheel_delta: 0.0,
            typed_chars: &[],
            keys_pressed: keys,
            ctrl_down: false,
            copy_pressed: false,
            cut_pressed: false,
            paste_text: None,
            select_all_pressed: false,
        }
    }

    #[test]
    fn hud_hotbar_renders_at_bottom_of_screen() {
        let mut ui = UiSystem::new();
        ui.screen = AppScreen::InGame;
        let gov = ResourceGovernor::new();
        let dbg = DebugTelemetry::default();
        let keys = idle_keys();
        let input = base_input(&keys);
        ui.update_and_build(1280.0, 720.0, 0.016, &input, &dbg, &gov);
        // Selected hotbar border is in the bottom region (y >= 620 px on a 720p screen)
        let has_bottom_quads = ui.verts.iter().any(|v| v.pos[1] >= 640.0);
        assert!(has_bottom_quads, "hotbar quads must sit near bottom of 720p viewport");
    }

    #[test]
    fn open_dropdown_blocks_clicks_to_widgets_behind_it() {
        let mut ui = UiSystem::new();
        ui.screen = AppScreen::Settings { from_pause: false };
        let gov = ResourceGovernor::new();
        let dbg = DebugTelemetry::default();
        let keys = idle_keys();

        // Render 1 frame to compute layout & click the Graphics Quality dropdown box
        let no_input = base_input(&keys);
        ui.update_and_build(1280.0, 720.0, 0.016, &no_input, &dbg, &gov);
        ui.widgets.open_dropdown = Some("dd_graphics_quality".into());
        // Render frame with dropdown open so `open_dropdown_rect` gets computed
        ui.update_and_build(1280.0, 720.0, 0.016, &no_input, &dbg, &gov);
        let pop_r = ui.widgets.open_dropdown_rect.expect("dropdown popup rect");
        let before_render_dist = ui.settings.render_distance;

        // Click on the 2nd option ("Medium") inside `pop_r`, over the slider below
        let mut click = base_input(&keys);
        click.mx = pop_r.x + pop_r.w * 0.5;
        click.my = pop_r.y + 45.0;
        click.left_down = true;
        click.left_pressed = true;
        let actions = ui.update_and_build(1280.0, 720.0, 0.016, &click, &dbg, &gov);
        assert!(actions.quality_changed);
        assert_eq!(ui.settings.graphics_quality, GraphicsQuality::Medium);
        assert!(ui.widgets.active_drag.is_none(), "slider behind dropdown must NOT start dragging");
        assert_ne!(before_render_dist, ui.settings.render_distance);
    }

    #[test]
    fn text_input_supports_select_all_copy_cut_paste() {
        let mut ws = WidgetState::default();
        ws.focused_input = Some("input_world_seed".to_string());
        ws.set_input_text("input_world_seed", "12345".to_string());
        let keys = idle_keys();

        let mut paste_frame = base_input(&keys);
        paste_frame.paste_text = Some("67890\n");
        assert_eq!(ws.handle_focused_text_input(&paste_frame, 24), None);
        assert_eq!(ws.input_text("input_world_seed"), "1234567890");

        let mut copy_frame = base_input(&keys);
        copy_frame.copy_pressed = true;
        assert_eq!(ws.handle_focused_text_input(&copy_frame, 24).as_deref(), Some("1234567890"));

        let mut cut_frame = base_input(&keys);
        cut_frame.cut_pressed = true;
        assert_eq!(ws.handle_focused_text_input(&cut_frame, 24).as_deref(), Some("1234567890"));
        assert_eq!(ws.input_text("input_world_seed"), "");

        ws.set_input_text("input_world_seed", "abc".to_string());
        let mut sel_all = base_input(&keys);
        sel_all.select_all_pressed = true;
        ws.handle_focused_text_input(&sel_all, 24);
        let mut replace = base_input(&keys);
        let typed = ['X'];
        replace.typed_chars = &typed;
        ws.handle_focused_text_input(&replace, 24);
        assert_eq!(ws.input_text("input_world_seed"), "X");
    }

    #[test]
    fn inventory_and_worlds_stay_within_viewport_bounds() {
        let mut ui = UiSystem::new();
        let gov = ResourceGovernor::new();
        let dbg = DebugTelemetry::default();
        let keys = idle_keys();
        let input = base_input(&keys);

        ui.screen = AppScreen::Worlds;
        ui.update_and_build(1280.0, 720.0, 0.016, &input, &dbg, &gov);
        for v in &ui.verts {
            assert!(v.pos[0] >= -1.0 && v.pos[0] <= 1281.0 && v.pos[1] >= -1.0 && v.pos[1] <= 721.0);
        }

        ui.screen = AppScreen::InGame;
        ui.inventory_open = true;
        ui.show_debug = true;
        ui.update_and_build(1280.0, 720.0, 0.016, &input, &dbg, &gov);
        for v in &ui.verts {
            assert!(v.pos[0] >= -1.0 && v.pos[0] <= 1281.0 && v.pos[1] >= -1.0 && v.pos[1] <= 721.0);
        }
    }
}
