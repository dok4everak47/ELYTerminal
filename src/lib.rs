#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

pub mod agents;
pub mod app;
pub mod badge;
pub mod blur;
pub mod files;
pub mod git;
pub mod menus;
pub mod pet;
pub mod sessions;
pub mod settings;
pub mod term;
#[cfg(test)]
mod testlog;
#[cfg(all(test, target_os = "linux"))]
mod testx11;
pub mod themes;
pub mod updates;
pub mod wallpaper;
pub mod workspace;
