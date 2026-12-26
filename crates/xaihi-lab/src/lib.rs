//! Optional, pack-defined sandbox for synthetic experiments and legacy .xai files.
pub mod defs;
pub mod event;
pub mod ids;
pub mod sim;
pub mod timeline;

pub use defs::*;
pub use event::*;
pub use ids::*;
pub use sim::*;

#[cfg(test)]
mod tests;
