//! StateCraft's renderer-independent, deterministic economic simulation.

mod economy;
mod model;
pub mod persistence;
mod scenario;

pub use economy::{Simulation, StepTimings};
pub use model::*;
pub use scenario::{provincial_slice_world, small_world, stress_world};

pub mod geography;
pub use geography::{GeoPolygon, earth_catalog, earth_world, peak_earth_world, province_adjacency};

pub mod natural;
pub mod terrain;

pub mod provincial_freight;

pub mod provincial_production;

pub mod inventory_migration;

pub mod campaign_logistics;

pub mod rankings;

pub mod development;

pub mod society;
pub use society::Society;
