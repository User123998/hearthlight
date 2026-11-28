//! Cozy zero-dependency GUI subsystem driven by JSON styles (`assets/ui/styles.json`),
//! YAML layouts (`assets/ui/*.yaml`), and the `1024x1024` Himalayan MSDF font.

#![allow(dead_code)]
#![cfg_attr(not(windows), allow(unused_imports))]

pub mod crafting;
pub mod layout;
pub mod msdf_font;
pub mod screens;
pub mod style;
pub mod widgets;

pub use screens::{AppScreen, DebugTelemetry, UiSystem};
pub use widgets::UiInputFrame;
