//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod addons;
pub mod agents;
pub mod arrange;
pub mod bubble;
pub mod calc;
pub mod codes;
pub mod combo;
pub mod config;
pub mod date;
pub mod edit;
pub mod feeds;
pub mod folders;
pub mod grab;
pub mod habits;
pub mod i18n;
pub mod ics;
pub mod layout;
pub mod looks;
pub mod packages;
pub mod parents;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod search;
pub mod share;
pub mod stash;
pub mod store;
pub mod talk;
pub mod tasks;
pub mod things;
pub mod toast;
pub mod tray_menu;
pub mod usage;
pub mod winget;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "Smooth";
