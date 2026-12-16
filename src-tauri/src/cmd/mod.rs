//! Every command the windows call, grouped by area. Each one is a thin layer over the module that
//! does the work; `run` in lib.rs registers them all.

pub mod agent;
pub mod app;
pub mod clips;
pub mod engines;
pub mod family;
pub mod finder;
pub mod launcher;
pub mod notch_pet;
pub mod playback;
pub mod speech;
