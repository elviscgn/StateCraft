//! StateCraft's renderer-independent, deterministic economic simulation.

mod economy;
mod model;
pub mod persistence;
mod scenario;

pub use economy::{Simulation, StepTimings};
pub use model::*;
pub use scenario::{small_world, stress_world};
