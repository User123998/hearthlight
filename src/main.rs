#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(special_module_name)]

mod lib;
mod engine;
mod maths;
mod render;
mod time_of_day;
mod ui;
mod vulkan;
mod win32;
mod world;

#[cfg(windows)]
fn main() {
    if let Err(e) = run_engine() {
        eprintln!("Fatal engine error: {e}");
    }
}

#[cfg(not(windows))]
fn main() {
    println!("lighting_engine targets Windows (x86_64-pc-windows-gnu / x86_64-pc-windows-msvc).");
}

#[cfg(windows)]
struct ActiveWorldSession {
    world: world::World,
    meta: world::storage::WorldMeta,
    player_feet: maths::Vec3,
    player_vel: maths::Vec3,
    on_ground: bool,
    camera: engine::camera::GameCamera,
    animator: engine::character::CharacterAnimator,
    time_of_day: f32,
    loading_elapsed: f32,
}

#[cfg(windows)]
fn run_engine() -> Result<(), String> {
    use engine::budget::ResourceGovernor;
    use engine::camera::GameCamera;
    use engine::character::CharacterAnimator;
    use maths::{Aabb, Frustum, IVec3, Vec3};
    use render::character::{build_character_mesh, character_held_light_pos, CharVertex};
    use render::quality::GraphicsQuality;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use time_of_day::{evaluate_atmosphere, format_clock, DayPhase};
    use ui::{AppScreen, DebugTelemetry, UiInputFrame, UiSystem};
    use vulkan::{FrameRenderParams, FrameStats, PendingUpload, Renderer};
    use win32::{
        clipboard_get_text, clipboard_set_text, HighResClock, Window, VK_CONTROL, VK_ESCAPE,
        VK_F3, VK_F5, VK_SHIFT, VK_SPACE, VK_TAB,
    };
    use world::block::BlockId;
    use world::chunk::CHUNK_W;
    use world::storage::{
        default_saves_root, delete_world, list_worlds, load_world_meta, make_unique_world_id,
        save_world_meta, unix_now_secs, SaveProgress, SharedSaveProgress, WorldMeta,
    };
    use world::World;

    let mut window = Window::new("Hearthlight — Voxel World Engine", 1600, 900)?;
    let mut renderer = Renderer::new(&window)?;

    let mut ui = UiSystem::new();
    let mut gov = ResourceGovernor::new();
    let saves_root: PathBuf = default_saves_root();
    let default_inv = ui.inventory.to_raw();
    ui.saved_worlds = list_worlds(&saves_root, default_inv);

    let mut session: Option<ActiveWorldSession> = None;
    let mut save_progress: Option<SharedSaveProgress> = None;
    let mut pending_uploads: Vec<PendingUpload> = Vec::with_capacity(256);
    let mut unloaded_sections: Vec<(i32, u8, i32)> = Vec::new();
    let mut char_verts: Vec<CharVertex> = Vec::new();
    let mut char_indices: Vec<u32> = Vec::new();

    let mut menu_camera = GameCamera::new(Vec3::new(0.0, 148.0, 0.0), 0.2, 0.14);
    let mut menu_time: f32 = 0.34;
    let mut time_accum = 0.0f32;
    let mut last_stats = FrameStats::default();
    let mut prev_vp_unjit = maths::Mat4::IDENTITY;
    let mut prev_taa_cam_pos = menu_camera.view_pos;
    let mut prev_taa_mode = ui.settings.camera_mode;
    let mut prev_taa_in_world = false;
    let mut taa_has_prev = false;
    let mut taa_frame_num: u64 = 0;

    let clock = HighResClock::new();
    let mut prev_t = clock.now_seconds();
    let mut fps_accum = 0.0f64;
    let mut fps_frames = 0u32;

    loop {
        window.poll_events();
        if window.state.should_close {
            if let Some(ref mut sess) = session {
                sync_meta_from_session(sess, &ui);
                let _ = save_world_meta(&saves_root, &sess.meta);
            }
            break;
        }

        let now = clock.now_seconds();
        let raw_dt = (now - prev_t) as f32;
        prev_t = now;
        let dt = raw_dt.clamp(0.0001, 0.05);
        time_accum += dt;
        gov.record_frame(raw_dt);

        if window.state.resized && window.state.width > 0 && window.state.height > 0 {
            renderer.recreate_swapchain(window.state.width, window.state.height)?;
        }

        let captures_mouse = matches!(ui.screen, AppScreen::InGame) && !ui.captures_mouse();
        window.set_cursor_capture(captures_mouse && window.state.focused);

        // Global UI / Modal hotkeys when inside a loaded world
        if matches!(ui.screen, AppScreen::InGame) {
            if window.state.input.is_key_pressed(VK_ESCAPE) {
                if ui.chat_open {
                    ui.chat_open = false;
                    ui.widgets.focused_input = None;
                } else if ui.inventory_open {
                    ui.inventory_open = false;
                    ui.inventory.return_craft_grid_to_pack();
                } else {
                    ui.screen = AppScreen::Pause;
                }
            } else if !ui.chat_open && window.state.input.is_key_pressed(0x45) {
                // E toggles Inventory / Crafting bench
                ui.toggle_inventory();
            } else if !ui.chat_open && !ui.inventory_open && window.state.input.is_key_pressed(0x54) {
                // T opens Chat
                ui.open_chat(false);
            } else if !ui.chat_open && !ui.inventory_open && window.state.input.is_key_pressed(0xBF) {
                // '/' opens Chat pre-filled with command prefix
                ui.open_chat(true);
            } else if window.state.input.is_key_pressed(VK_F3) {
                ui.show_debug = !ui.show_debug;
            } else if !ui.chat_open && !ui.inventory_open && window.state.input.is_key_pressed(VK_F5) {
                ui.settings.camera_mode = ui.settings.camera_mode.toggle();
            } else if !ui.chat_open && !ui.inventory_open && window.state.input.is_key_pressed(0x46) {
                // F toggles Walk / Fly
                ui.settings.fly_mode = !ui.settings.fly_mode;
                if let Some(ref mut sess) = session {
                    sess.player_vel.y = 0.0;
                }
            } else if !ui.chat_open && !ui.inventory_open && window.state.input.is_key_pressed(0x4C) {
                // L toggles held torch light
                ui.settings.held_light_on = !ui.settings.held_light_on;
            }
        } else if matches!(ui.screen, AppScreen::Pause) && window.state.input.is_key_pressed(VK_ESCAPE) {
            ui.screen = AppScreen::InGame;
        } else if matches!(ui.screen, AppScreen::Settings { .. }) && window.state.input.is_key_pressed(VK_ESCAPE) {
            if let AppScreen::Settings { from_pause } = ui.screen {
                ui.screen = if from_pause { AppScreen::Pause } else { AppScreen::Home };
            }
        }

        // Update active simulation or scenic menu backdrop using exact Vulkan swapchain viewport
        let (ext_w, ext_h) = renderer.extent();
        let (win_w, win_h) = (ext_w.max(1) as f32, ext_h.max(1) as f32);
        let quality_profile = ui.settings.graphics_quality.profile();
        char_verts.clear();
        char_indices.clear();

        let (cam_pos, cam_fwd, held_light_pos, vp_unjit, inv_vp_unjit, cur_time, selection_block, target_block_name, telemetry) =
            if let Some(ref mut sess) = session {
                sess.world.set_render_radius(ui.settings.render_distance);
                sess.world.set_region_cache_limit(quality_profile.max_cached_regions);
                sess.world.poll_events(&mut pending_uploads, &mut unloaded_sections);
                for sec_key in unloaded_sections.drain(..) {
                    renderer.unload_section(sec_key);
                }

                // LoadingWorld barrier until initial spawn chunks settle
                if matches!(ui.screen, AppScreen::LoadingWorld) {
                    sess.loading_elapsed += dt;
                    let loaded = sess.world.loaded_columns();
                    ui.load_progress = (loaded as f32 / 24.0).clamp(0.05, 1.0);
                    ui.load_status = format!("Building world & skylight ({loaded} / 24 chunks)...");
                    if (sess.world.is_chunk_loaded_at(sess.player_feet) && loaded >= 9)
                        || sess.loading_elapsed >= 1.5
                    {
                        sess.camera.sync_teleport(sess.player_feet);
                        ui.screen = AppScreen::InGame;
                    }
                }

                if matches!(ui.screen, AppScreen::InGame) {
                    let speed_mul = ui.settings.time_speed_multiplier();
                    sess.time_of_day = (sess.time_of_day + dt * (1.0 / 900.0) * speed_mul).rem_euclid(1.0);
                }

                sess.camera.mode = ui.settings.camera_mode;
                sess.camera.base_fov_deg = ui.settings.fov_deg;

                let in_world_control = matches!(ui.screen, AppScreen::InGame) && !ui.captures_mouse();
                if in_world_control {
                    sess.camera.apply_look_delta(
                        window.state.input.mouse_dx,
                        window.state.input.mouse_dy,
                        ui.settings.mouse_sensitivity,
                    );
                    for i in 0..9 {
                        if window.state.input.is_key_pressed(0x31 + i) {
                            ui.inventory.selected_hotbar = i;
                        }
                    }
                    let wheel = window.state.input.wheel_delta;
                    if wheel.abs() > 0.1 {
                        if sess.camera.is_third_person() && window.state.input.is_key_down(VK_CONTROL) {
                            sess.camera.adjust_third_person_zoom(wheel);
                        } else {
                            let step = if wheel > 0.0 { 8 } else { 1 };
                            ui.inventory.selected_hotbar = (ui.inventory.selected_hotbar + step) % 9;
                        }
                    }
                }

                let mut sprinting = false;
                let feet_blk = sess.world.get_block(
                    sess.player_feet.x.floor() as i32,
                    sess.player_feet.y.floor() as i32,
                    sess.player_feet.z.floor() as i32,
                );
                let in_water = feet_blk.is_water_like();

                if in_world_control {
                    let fwd = sess.camera.forward_flat();
                    let right = fwd.cross(Vec3::Y).normalize();
                    let mut wish = Vec3::ZERO;
                    if window.state.input.is_key_down(0x57) { wish += fwd; }
                    if window.state.input.is_key_down(0x53) { wish -= fwd; }
                    if window.state.input.is_key_down(0x44) { wish += right; }
                    if window.state.input.is_key_down(0x41) { wish -= right; }
                    sprinting = window.state.input.is_key_down(VK_SHIFT) || window.state.input.is_key_down(0xA0);

                    if ui.settings.fly_mode {
                        let base_speed = if sprinting { 28.0 } else { 13.5 };
                        let wish_n = if wish.length_sq() > 1e-4 { wish.normalize() } else { Vec3::ZERO };
                        sess.player_vel.x = wish_n.x * base_speed;
                        sess.player_vel.z = wish_n.z * base_speed;
                        sess.player_vel.y = 0.0;
                        if window.state.input.is_key_down(VK_SPACE) { sess.player_vel.y += base_speed * 0.85; }
                        if window.state.input.is_key_down(VK_CONTROL) { sess.player_vel.y -= base_speed * 0.85; }
                        sess.player_feet += sess.player_vel * dt;
                        sess.on_ground = false;
                    } else {
                        let move_speed = if in_water {
                            4.1
                        } else if sprinting {
                            7.6
                        } else {
                            4.9
                        };
                        let wish_n = if wish.length_sq() > 1e-4 { wish.normalize() } else { Vec3::ZERO };
                        let accel = if sess.on_ground || in_water { 22.0 } else { 8.0 };
                        let alpha = (accel * dt).clamp(0.0, 1.0);
                        sess.player_vel.x += (wish_n.x * move_speed - sess.player_vel.x) * alpha;
                        sess.player_vel.z += (wish_n.z * move_speed - sess.player_vel.z) * alpha;

                        if in_water {
                            sess.player_vel.y -= 9.5 * dt;
                            if window.state.input.is_key_down(VK_SPACE) {
                                sess.player_vel.y = (sess.player_vel.y + 22.0 * dt).min(4.8);
                            }
                            sess.player_vel.y = sess.player_vel.y.clamp(-5.5, 5.2);
                        } else {
                            sess.player_vel.y = (sess.player_vel.y - 26.0 * dt).max(-44.0);
                            if sess.on_ground && window.state.input.is_key_down(VK_SPACE) {
                                sess.player_vel.y = 8.9;
                                sess.on_ground = false;
                            }
                        }

                        let (new_feet, new_vel, ground) =
                            sess.world.move_player_walk(sess.player_feet, sess.player_vel, dt, sess.on_ground);
                        sess.player_feet = new_feet;
                        sess.player_vel = new_vel;
                        sess.on_ground = ground;
                    }
                } else {
                    sess.player_vel = Vec3::ZERO;
                }

                let world_ref = &sess.world;
                sess.camera.update(
                    sess.player_feet,
                    sess.player_vel,
                    sess.on_ground,
                    in_water,
                    sprinting,
                    ui.settings.fly_mode,
                    dt,
                    |v| world_ref.get_block(v.x, v.y, v.z).is_solid_collision(),
                );
                sess.world.update_player_center(sess.player_feet, sess.camera.forward_flat());

                let target = if matches!(ui.screen, AppScreen::InGame) {
                    sess.camera.raycast_target(6.0, |v| world_ref.get_block(v.x, v.y, v.z).is_raycast_target())
                } else {
                    None
                };

                if in_world_control {
                    if let Some(hit) = target {
                        if window.state.input.left_pressed {
                            let broken = sess.world.get_block(hit.block.x, hit.block.y, hit.block.z);
                            if broken != BlockId::Air {
                                sess.world.edit_block(hit.block.x, hit.block.y, hit.block.z, BlockId::Air);
                                ui.inventory.add_block(broken, 1);
                                sess.animator.trigger_swing();
                            }
                        }
                        if window.state.input.right_pressed {
                            let slot = &mut ui.inventory.slots[ui.inventory.selected_hotbar];
                            if !slot.is_empty() && !slot.block_id().is_water_like() {
                                let p = hit.prev;
                                if p.y >= 1 && p.y < 255 {
                                    let pbox = Aabb::from_feet(sess.player_feet, 0.30, 1.75);
                                    if !pbox.overlaps_voxel(IVec3::new(p.x, p.y, p.z)) {
                                        sess.world.edit_block(p.x, p.y, p.z, slot.block_id());
                                        slot.count -= 1;
                                        if slot.count == 0 {
                                            *slot = ui::crafting::ItemStack::EMPTY;
                                        }
                                        sess.animator.trigger_swing();
                                    }
                                }
                            }
                        }
                    }
                }

                let mut third_person_light = None;
                let (body_sky, body_blk) = sess.world.get_light_pair(sess.player_feet + Vec3::new(0.0, 1.2, 0.0));
                if sess.camera.is_third_person() {
                    let pose = sess.animator.update(
                        sess.player_feet,
                        sess.player_vel,
                        sess.camera.yaw,
                        sess.camera.pitch,
                        sess.on_ground,
                        in_water,
                        ui.settings.fly_mode,
                        ui.inventory.held_block(),
                        ui.settings.held_light_on,
                        body_sky,
                        body_blk,
                        dt,
                    );
                    if ui.settings.held_light_on && ui.inventory.held_block().held_light_spec().is_some() {
                        third_person_light = Some(character_held_light_pos(&pose));
                    }
                    let (cv, ci) = build_character_mesh(&pose);
                    char_verts = cv;
                    char_indices = ci;
                } else {
                    // Keep animator phase coherent seamlessly when toggling back to 3rd person
                    sess.animator.snap_yaw(sess.camera.yaw);
                }

                let aspect = (win_w / win_h).max(0.1);
                let vp = sess.camera.proj_matrix(aspect).mul(sess.camera.view_matrix());
                let inv_vp = vp.inverse();
                let (h, m) = format_clock(sess.time_of_day);
                let phase = evaluate_atmosphere(sess.time_of_day).phase.name();
                let (temp_c, rain_rel) = sess.world.sample_climate(sess.camera.view_pos);
                let (cam_sky, cam_blk) = sess.world.get_light_pair(sess.camera.view_pos);

                let tgt_str = match target {
                    Some(hit) => format!("Target: {}", sess.world.get_block(hit.block.x, hit.block.y, hit.block.z).name()),
                    None => "Target: Air".into(),
                };
                let cx = (sess.player_feet.x.floor() as i32).div_euclid(CHUNK_W as i32);
                let cz = (sess.player_feet.z.floor() as i32).div_euclid(CHUNK_W as i32);

                gov.loaded_chunks = sess.world.loaded_columns();
                gov.cached_regions = sess.world.cached_regions();
                gov.pending_uploads = pending_uploads.len();

                let dbg = DebugTelemetry {
                    pos: [sess.player_feet.x, sess.player_feet.y, sess.player_feet.z],
                    facing: compass_dir(sess.camera.forward()),
                    chunk: (cx, cz),
                    climate: (temp_c, (rain_rel * 100.0).round() as u8),
                    sky_light: cam_sky,
                    blk_light: cam_blk,
                    held_lit: ui.settings.held_light_on && ui.inventory.held_block().held_light_spec().is_some(),
                    on_ground: sess.on_ground,
                    camera_mode: sess.camera.mode.label(),
                    target_name: tgt_str.clone(),
                    time_label: format!("{h:02}:{m:02} {phase}"),
                    hud_status: format!(
                        "{h:02}:{m:02} {phase}  |  {}  |  {}  |  {:.0} FPS",
                        if ui.settings.fly_mode { "FLY" } else { "WALK" },
                        sess.camera.mode.label(),
                        gov.avg_fps(),
                    ),
                    world_name: sess.meta.name.clone(),
                    swapchain_w: renderer.extent().0,
                    swapchain_h: renderer.extent().1,
                    pending_uploads: pending_uploads.len(),
                };
                let sel_blk = target.map(|t| [t.block.x, t.block.y, t.block.z]);
                let held_lp = third_person_light.unwrap_or_else(|| {
                    sess.camera.view_pos + sess.camera.view_dir() * 0.35 + Vec3::new(0.0, -0.18, 0.0)
                });
                (
                    sess.camera.view_pos,
                    sess.camera.view_dir(),
                    held_lp,
                    vp,
                    inv_vp,
                    sess.time_of_day,
                    sel_blk,
                    tgt_str,
                    dbg,
                )
            } else {
                // Scenic live procedural sky backdrop for Home / Worlds / Settings menus
                menu_time = (menu_time + dt * 0.008).rem_euclid(1.0);
                menu_camera.yaw = (menu_camera.yaw + dt * 0.04).rem_euclid(std::f32::consts::TAU);
                menu_camera.pitch = 0.14;
                menu_camera.base_fov_deg = ui.settings.fov_deg;
                menu_camera.current_fov_deg = ui.settings.fov_deg;
                let aspect = (win_w / win_h).max(0.1);
                let vp = menu_camera.proj_matrix(aspect).mul(menu_camera.view_matrix());
                let inv_vp = vp.inverse();
                gov.loaded_chunks = 0;
                gov.cached_regions = 0;
                gov.pending_uploads = 0;
                (
                    menu_camera.view_pos,
                    menu_camera.forward(),
                    menu_camera.view_pos,
                    vp,
                    inv_vp,
                    menu_time,
                    None,
                    String::new(),
                    DebugTelemetry::default(),
                )
            };

        let _ = target_block_name;

        // Poll async save progress if SavingWorld is active
        if matches!(ui.screen, AppScreen::SavingWorld { .. }) {
            if let Some(ref prog) = save_progress {
                ui.save_snapshot = prog.lock().unwrap().clone();
            }
        }

        // Update & draw cozy JSON/YAML/MSDF UI tree
        let mouse_pos = window.client_cursor_pos();
        let clip_paste = if window.state.input.paste_pressed {
            clipboard_get_text()
        } else {
            None
        };
        let ui_input = UiInputFrame {
            mx: mouse_pos.0,
            my: mouse_pos.1,
            left_down: window.state.input.left_down,
            left_pressed: window.state.input.left_pressed,
            left_released: window.state.input.left_released,
            right_pressed: window.state.input.right_pressed,
            wheel_delta: window.state.input.wheel_delta,
            typed_chars: &window.state.input.typed_chars,
            keys_pressed: &window.state.input.keys_pressed,
            ctrl_down: window.state.input.ctrl_down,
            copy_pressed: window.state.input.copy_pressed,
            cut_pressed: window.state.input.cut_pressed,
            paste_text: clip_paste.as_deref(),
            select_all_pressed: window.state.input.select_all_pressed,
        };
        let ui_actions = ui.update_and_build(win_w, win_h, dt, &ui_input, &telemetry, &gov);
        if let Some(ref copy_txt) = ui_actions.copy_clipboard {
            let _ = clipboard_set_text(copy_txt);
        }

        // Execute UI actions cleanly
        if ui_actions.exit_requested {
            if let Some(ref mut sess) = session {
                sync_meta_from_session(sess, &ui);
                let _ = save_world_meta(&saves_root, &sess.meta);
            }
            break;
        }
        if let Some(t_set) = ui_actions.set_time_of_day {
            if let Some(ref mut sess) = session {
                sess.time_of_day = t_set;
            }
        }
        if let Some(cmd_text) = ui_actions.chat_command {
            handle_chat_command(&cmd_text, &mut ui, &mut session);
        }
        if let Some((new_name, seed_opt)) = ui_actions.create_world {
            renderer.clear_sections();
            pending_uploads.clear();
            taa_has_prev = false;
            let seed = seed_opt.unwrap_or_else(|| unix_now_secs() ^ 0x51A7_E042_9C1D_7B33);
            let id = make_unique_world_id(&saves_root, &new_name);
            let world_dir = saves_root.join(&id);
            let world = World::new_in_dir(seed, Some(world_dir));
            let spawn = world.spawn_pos;
            let starter = ui::crafting::InventoryState::starter_kit();
            let meta = WorldMeta::new(id, new_name.clone(), seed, [spawn.x, spawn.y, spawn.z], starter.to_raw());
            let _ = save_world_meta(&saves_root, &meta);
            ui.inventory = starter;
            ui.active_world_name = new_name;
            ui.load_progress = 0.05;
            ui.load_status = "Generating terrain & skylight...".into();
            ui.screen = AppScreen::LoadingWorld;
            ui.saved_worlds = list_worlds(&saves_root, ui.inventory.to_raw());
            let cam = GameCamera::new(spawn, meta.player_yaw, meta.player_pitch);
            let anim = CharacterAnimator::new(meta.player_yaw);
            session = Some(ActiveWorldSession {
                world,
                meta,
                player_feet: spawn,
                player_vel: Vec3::ZERO,
                on_ground: false,
                camera: cam,
                animator: anim,
                time_of_day: 0.34,
                loading_elapsed: 0.0,
            });
        }
        if let Some(load_id) = ui_actions.load_world_id {
            let fallback_inv = ui::crafting::InventoryState::starter_kit().to_raw();
            if let Ok(meta) = load_world_meta(&saves_root, &load_id, fallback_inv) {
                renderer.clear_sections();
                pending_uploads.clear();
                taa_has_prev = false;
                let world_dir = saves_root.join(&meta.id);
                let world = World::new_in_dir(meta.seed, Some(world_dir));
                ui.inventory = ui::crafting::InventoryState::from_raw(&meta.inventory, meta.hotbar_sel);
                ui.settings.fly_mode = meta.flying;
                ui.settings.held_light_on = meta.held_light_on;
                ui.active_world_name = meta.name.clone();
                ui.load_progress = 0.05;
                ui.load_status = "Restoring saved regions...".into();
                ui.screen = AppScreen::LoadingWorld;
                let p = Vec3::new(meta.player_pos[0], meta.player_pos[1], meta.player_pos[2]);
                let cam = GameCamera::new(p, meta.player_yaw, meta.player_pitch);
                let anim = CharacterAnimator::new(meta.player_yaw);
                let t_day = meta.time_of_day;
                session = Some(ActiveWorldSession {
                    world,
                    meta,
                    player_feet: p,
                    player_vel: Vec3::ZERO,
                    on_ground: false,
                    camera: cam,
                    animator: anim,
                    time_of_day: t_day,
                    loading_elapsed: 0.0,
                });
            } else {
                let _ = fallback_inv;
            }
        }
        if let Some(del_id) = ui_actions.delete_world_id {
            let _ = delete_world(&saves_root, &del_id);
            ui.saved_worlds = list_worlds(&saves_root, ui.inventory.to_raw());
        }
        if ui_actions.save_world_requested || ui_actions.save_and_quit_requested {
            if let Some(ref mut sess) = session {
                sync_meta_from_session(sess, &ui);
                let _ = save_world_meta(&saves_root, &sess.meta);
                let prog = Arc::new(Mutex::new(SaveProgress {
                    active: true,
                    saved: 0,
                    total: 1,
                    finished: false,
                    status: "Preparing region snapshot...".into(),
                    error: None,
                }));
                sess.world.begin_save_all(Arc::clone(&prog));
                save_progress = Some(prog);
            }
        }
        if ui_actions.finished_quit_to_menu {
            save_progress = None;
            session = None;
            pending_uploads.clear();
            unloaded_sections.clear();
            renderer.clear_sections();
            taa_has_prev = false;
            ui.chat_open = false;
            ui.inventory_open = false;
            ui.saved_worlds = list_worlds(&saves_root, ui.inventory.to_raw());
        }

        // Apply 16-phase Halton TAA sub-pixel jitter and track unjittered reprojection matrices
        taa_frame_num = taa_frame_num.wrapping_add(1);
        let (taa_jx, taa_jy) = maths::taa_jitter_ndc(taa_frame_num, win_w, win_h);
        let view_proj = maths::apply_taa_jitter(vp_unjit, taa_jx, taa_jy);
        let inv_view_proj = view_proj.inverse();
        let in_world_now = session.is_some() && !matches!(ui.screen, AppScreen::LoadingWorld);
        let taa_valid = taa_has_prev
            && in_world_now == prev_taa_in_world
            && (!in_world_now || ui.settings.camera_mode == prev_taa_mode)
            && (cam_pos - prev_taa_cam_pos).length_sq() < 400.0
            && !window.state.resized;
        let taa_params = [taa_jx, taa_jy, if taa_valid { 1.0 } else { 0.0 }, 0.28];

        // Build FrameUbo
        let ubo = build_frame_ubo(
            view_proj,
            inv_view_proj,
            prev_vp_unjit,
            inv_vp_unjit,
            taa_params,
            cam_pos,
            cam_fwd,
            held_light_pos,
            time_accum,
            cur_time,
            &ui,
            &session,
            renderer.swapchain_is_srgb(),
            win_w,
            win_h,
        );

        let params = FrameRenderParams {
            ubo,
            frustum: Frustum::from_view_proj(vp_unjit),
            camera_pos: cam_pos,
            selection_block,
            char_verts: &char_verts,
            char_indices: &char_indices,
            ui_verts: &ui.verts,
            ui_indices: &ui.indices,
            ui_batches: &ui.batches,
            max_uploads_per_frame: gov.adaptive_upload_budget(ui.settings.graphics_quality),
        };

        if let Some(stats) = renderer.render_frame(&params, &mut pending_uploads)? {
            last_stats = stats;
            prev_vp_unjit = vp_unjit;
            prev_taa_cam_pos = cam_pos;
            prev_taa_mode = ui.settings.camera_mode;
            prev_taa_in_world = in_world_now;
            taa_has_prev = true;
        } else {
            taa_has_prev = false;
        }
        gov.visible_sections = last_stats.visible_sections;
        gov.active_sections = last_stats.loaded_sections;
        gov.vram_slabs = last_stats.gpu_slabs;
        gov.vram_used_bytes = (last_stats.gpu_used_mb * 1024.0 * 1024.0) as u64;
        gov.vram_capacity_bytes = (last_stats.vram_capacity_mb * 1024.0 * 1024.0) as u64;

        fps_accum += raw_dt as f64;
        fps_frames += 1;
        if fps_accum >= 0.45 {
            let fps = fps_frames as f64 / fps_accum;
            if let Some(ref sess) = session {
                let (hh, mm) = format_clock(sess.time_of_day);
                window.set_title(&format!(
                    "Hearthlight — {} | {:.0} FPS | {} | {}",
                    sess.meta.name,
                    fps,
                    ui.settings.graphics_quality.label(),
                    format!("{hh:02}:{mm:02}"),
                ));
            } else {
                window.set_title(&format!("Hearthlight — {:.0} FPS", fps));
            }
            fps_accum = 0.0;
            fps_frames = 0;
        }
        let _ = (VK_TAB, DayPhase::Midday, GraphicsQuality::High);
    }

    Ok(())
}

#[cfg(windows)]
fn sync_meta_from_session(sess: &mut ActiveWorldSession, ui: &ui::UiSystem) {
    sess.meta.player_pos = [sess.player_feet.x, sess.player_feet.y, sess.player_feet.z];
    sess.meta.player_yaw = sess.camera.yaw;
    sess.meta.player_pitch = sess.camera.pitch;
    sess.meta.time_of_day = sess.time_of_day;
    sess.meta.flying = ui.settings.fly_mode;
    sess.meta.held_light_on = ui.settings.held_light_on;
    sess.meta.hotbar_sel = ui.inventory.selected_hotbar;
    sess.meta.inventory = ui.inventory.to_raw();
    sess.meta.last_played_secs = world::storage::unix_now_secs();
    sess.meta.saved_chunks = sess.world.loaded_columns();
}

#[cfg(windows)]
fn handle_chat_command(
    raw: &str,
    ui: &mut ui::UiSystem,
    session: &mut Option<ActiveWorldSession>,
) {
    if !raw.starts_with('/') {
        ui.push_chat(format!("Traveler: {raw}"), false);
        return;
    }
    let parts: Vec<&str> = raw[1..].split_whitespace().collect();
    if parts.is_empty() {
        return;
    }
    match parts[0].to_ascii_lowercase().as_str() {
        "help" => {
            ui.push_chat("Commands: /time <dawn|morning|noon|golden|dusk|night|0..1>, /camera <1st|3rd>, /fly, /quality <low|medium|high|max>, /tp <x> <y> <z>, /seed, /clear", true);
        }
        "clear" => {
            ui.chat_log.clear();
        }
        "fly" => {
            ui.settings.fly_mode = !ui.settings.fly_mode;
            if let Some(ref mut s) = session {
                s.player_vel.y = 0.0;
            }
            ui.push_chat(format!("Fly mode: {}", ui.settings.fly_mode), true);
        }
        "camera" | "cam" | "view" => {
            if let Some(arg) = parts.get(1) {
                ui.settings.camera_mode = match arg.to_ascii_lowercase().as_str() {
                    "front" | "f" => engine::camera::CameraMode::ThirdPersonFront,
                    "3rd" | "third" | "back" | "3" => engine::camera::CameraMode::ThirdPersonBack,
                    _ => engine::camera::CameraMode::FirstPerson,
                };
            } else {
                ui.settings.camera_mode = ui.settings.camera_mode.toggle();
            }
            ui.push_chat(format!("Camera set to {}", ui.settings.camera_mode.label()), true);
        }
        "quality" => {
            if let Some(arg) = parts.get(1).and_then(|s| render::quality::GraphicsQuality::from_str_name(s)) {
                ui.settings.graphics_quality = arg;
                ui.settings.render_distance = arg.profile().default_render_distance;
                ui.push_chat(format!("Graphics preset set to {}", arg.label()), true);
            } else {
                ui.push_chat("Usage: /quality <low|medium|high|max>", true);
            }
        }
        "time" => {
            if let Some(arg) = parts.get(1) {
                let target = match arg.to_ascii_lowercase().as_str() {
                    "dawn" | "sunrise" => Some(0.24),
                    "morning" => Some(0.36),
                    "noon" | "day" => Some(0.50),
                    "golden" | "sunset" => Some(0.71),
                    "dusk" => Some(0.77),
                    "night" | "midnight" => Some(0.02),
                    num => num.parse::<f32>().ok().map(|v| v.clamp(0.0, 1.0)),
                };
                if let Some(t) = target {
                    if let Some(ref mut s) = session {
                        s.time_of_day = t;
                    }
                    ui.push_chat(format!("Time set to {t:.2}"), true);
                } else {
                    ui.push_chat("Unknown time preset.", true);
                }
            }
        }
        "tp" => {
            if parts.len() >= 4 {
                if let (Ok(x), Ok(y), Ok(z)) = (
                    parts[1].parse::<f32>(),
                    parts[2].parse::<f32>(),
                    parts[3].parse::<f32>(),
                ) {
                    if let Some(ref mut s) = session {
                        s.player_feet = maths::Vec3::new(x, y, z);
                        s.player_vel = maths::Vec3::ZERO;
                        s.camera.sync_teleport(s.player_feet);
                    }
                    ui.push_chat(format!("Teleported to {x:.1}, {y:.1}, {z:.1}"), true);
                }
            } else {
                ui.push_chat("Usage: /tp <x> <y> <z>", true);
            }
        }
        "seed" => {
            if let Some(ref s) = session {
                let _ = win32::clipboard_set_text(&s.meta.seed.to_string());
                ui.push_chat(format!("World Seed: {} (copied to clipboard)", s.meta.seed), true);
            }
        }
        other => {
            ui.push_chat(format!("Unknown command `/{other}`. Try /help"), true);
        }
    }
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn build_frame_ubo(
    view_proj: maths::Mat4,
    inv_view_proj: maths::Mat4,
    prev_view_proj: maths::Mat4,
    inv_view_proj_unjittered: maths::Mat4,
    taa_params: [f32; 4],
    cam_pos: maths::Vec3,
    _cam_fwd: maths::Vec3,
    held_light_pos: maths::Vec3,
    time_accum: f32,
    time_of_day: f32,
    ui: &ui::UiSystem,
    session: &Option<ActiveWorldSession>,
    swapchain_is_srgb: bool,
    win_w: f32,
    win_h: f32,
) -> vulkan::renderer::FrameUbo {
    use time_of_day::evaluate_atmosphere;
    use world::atmosphere::{CLOUD_VOX_XZ, CLOUD_VOX_Y};
    use world::chunk::WATER_LEVEL;

    let atmo = evaluate_atmosphere(time_of_day);
    let qprof = ui.settings.graphics_quality.profile();
    let active_dist = ui.settings.render_distance as f32 * 16.0;
    // Extend clouds to the true sky horizon distance without clipping overhead along terrain render distance
    let fade_end = qprof.cloud_distance.max(active_dist * 2.5);
    let fade_start = (fade_end * 0.56).max(240.0);

    let (cam_sky, submerged_depth) = if let Some(ref sess) = session {
        let cs = sess.world.get_skylight_norm(cam_pos);
        let cx = cam_pos.x.floor() as i32;
        let cy = cam_pos.y.floor() as i32;
        let cz = cam_pos.z.floor() as i32;
        let head_blk = sess.world.get_block(cx, cy, cz);
        let sub = if head_blk.is_water_like() {
            let mut top_wy = cy;
            while top_wy < 254 && (top_wy - cy) < 64 {
                if sess.world.get_block(cx, top_wy + 1, cz).is_water_like() {
                    top_wy += 1;
                } else {
                    break;
                }
            }
            let surf_y = top_wy as f32 + 0.875;
            if cam_pos.y <= surf_y {
                (surf_y - cam_pos.y).max(0.05)
            } else {
                0.0
            }
        } else {
            0.0
        };
        (cs, sub)
    } else {
        (1.0, 0.0)
    };

    let (hl_pos_rad, hl_col_mul) = if ui.settings.held_light_on {
        if let Some((radius, col, flickers)) = ui.inventory.held_block().held_light_spec() {
            let flicker = if flickers {
                0.94 + 0.06 * (time_accum * 7.2).sin()
            } else {
                1.0
            };
            let lp = held_light_pos;
            (
                [lp.x, lp.y, lp.z, radius * flicker],
                [col[0] * flicker, col[1] * flicker, col[2] * flicker, ui.settings.fog_scale],
            )
        } else {
            ([0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, ui.settings.fog_scale])
        }
    } else {
        ([0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, ui.settings.fog_scale])
    };

    vulkan::renderer::FrameUbo {
        view_proj,
        inv_view_proj,
        camera_pos_time: [cam_pos.x, cam_pos.y, cam_pos.z, time_accum],
        sun_dir_intensity: [atmo.sun_dir.x, atmo.sun_dir.y, atmo.sun_dir.z, atmo.sun_intensity],
        moon_dir_intensity: [atmo.moon_dir.x, atmo.moon_dir.y, atmo.moon_dir.z, atmo.moon_intensity],
        sun_color_mie_g: [atmo.sun_color.x, atmo.sun_color.y, atmo.sun_color.z, atmo.mie_g],
        moon_color_mie_str: [atmo.moon_color.x, atmo.moon_color.y, atmo.moon_color.z, atmo.mie_strength],
        sky_zenith_star: [atmo.sky_zenith.x, atmo.sky_zenith.y, atmo.sky_zenith.z, atmo.star_visibility],
        sky_horizon_purkinje: [atmo.sky_horizon.x, atmo.sky_horizon.y, atmo.sky_horizon.z, atmo.purkinje_factor],
        sun_glow_fog_dens: [atmo.sun_glow_color.x, atmo.sun_glow_color.y, atmo.sun_glow_color.z, atmo.fog_density],
        amb_sky_int: [atmo.ambient_sky.x, atmo.ambient_sky.y, atmo.ambient_sky.z, atmo.ambient_intensity],
        amb_ground_exposure: [atmo.ambient_ground.x, atmo.ambient_ground.y, atmo.ambient_ground.z, atmo.exposure],
        cloud_lit_water_lvl: [atmo.cloud_lit.x, atmo.cloud_lit.y, atmo.cloud_lit.z, WATER_LEVEL as f32 - 0.125],
        cloud_shadow_submerged: [atmo.cloud_shadow.x, atmo.cloud_shadow.y, atmo.cloud_shadow.z, submerged_depth],
        cloud_silver_cam_sky: [atmo.cloud_silver.x, atmo.cloud_silver.y, atmo.cloud_silver.z, cam_sky],
        grade_tint_flags: [atmo.grade_tint.x, atmo.grade_tint.y, atmo.grade_tint.z, if swapchain_is_srgb { 1.0 } else { 0.0 }],
        screen_proj_params: [win_w, win_h, 0.1, 3600.0],
        held_light_pos_radius: hl_pos_rad,
        held_light_color_fog_mul: hl_col_mul,
        cloud_params: [fade_start, fade_end, CLOUD_VOX_XZ, CLOUD_VOX_Y],
        quality_flags: [qprof.water_quality as f32, qprof.ao_strength, qprof.cloud_distance, active_dist],
        prev_view_proj,
        inv_view_proj_unjittered,
        taa_params,
    }
}

#[cfg(windows)]
fn compass_dir(fwd: maths::Vec3) -> &'static str {
    let ax = fwd.x.abs();
    let az = fwd.z.abs();
    if ax > az {
        if fwd.x > 0.0 { "East (+X)" } else { "West (-X)" }
    } else if fwd.z > 0.0 {
        "South (+Z)"
    } else {
        "North (-Z)"
    }
}
