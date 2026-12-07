#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

pub mod about;
pub mod activity;
pub mod agents;
pub mod app;
pub mod badge;
pub mod blocks;
pub mod blur;
pub mod design;
pub mod environment;
pub mod files;
pub mod focus;
pub mod git;
pub mod housekeeping;
pub mod launcher;
pub mod layout;
pub mod localhost;
pub mod memory;
pub mod menus;
pub mod mission;
pub mod models;
pub mod palette;
pub mod paths;
pub mod pet;
pub mod ports;
pub mod quick;
pub mod review;
pub mod sessions;
pub mod settings;
pub mod skills;
pub mod term;
#[cfg(test)]
mod testlog;
#[cfg(all(test, target_os = "linux"))]
mod testx11;
pub mod themes;
pub mod ui;
pub mod updates;
pub mod wallpaper;
pub mod workspace;
pub mod worktree;
