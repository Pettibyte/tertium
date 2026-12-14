//! Discover Tertium page sources and check screens against compiled Rust contracts.

mod controls;
mod project;
mod schema;
mod screen;
mod theme;
mod walker;

pub use controls::{
    ControlComponent, ControlPackage, RendererSupport, register_catalogs, renderer_support,
};
pub use project::{DrawerEntry, Page, Project, discover};
pub use screen::{action_sources, check_project_screen, check_screen};
pub use theme::{Theme, ThemeColors, ThemeDensity, ThemeMode};
