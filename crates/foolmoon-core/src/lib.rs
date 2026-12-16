//! What every FoolMoon app shares, whatever it is written in or drawn with.
//!
//! * [`theme`]: the look. A few choices (a material, a stone, where the light comes from) worked out
//!   into colours and shadows, the same numbers in every app.
//! * [`shared`]: the files the apps keep together, written whole and one writer at a time.
//! * [`apps`]: which FoolMoon apps are on this PC, where, and in which version.
//! * [`pipe`]: one app asking another, with a limit on how long either may take.
//! * [`system`]: one window per app, the battery being saved, and what a process really uses.

pub mod apps;
pub mod pipe;
pub mod shared;
pub mod system;
pub mod theme;

pub use theme::{Choice, Color, Finish, Look, Material, Shade, Theme, Tokens};
