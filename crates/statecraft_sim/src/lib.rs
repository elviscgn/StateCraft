//! StateCraft's renderer-independent, deterministic economic simulation.

pub mod calibration;
pub mod coastline;
pub mod economy;
pub mod goods;
pub mod households;
pub mod industrialisation;
mod model;
pub mod persistence;
pub mod plant_freight;
pub mod pricing;
pub mod progress;
pub mod projects;
pub mod reporting;
mod scenario;
pub mod services;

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

pub mod policy;
pub use policy::{Policy, may_trade};

pub mod corridors;
pub mod credit;
pub mod debt;
pub mod demography;
pub mod enterprise;
pub use credit::LoanKind;
pub use enterprise::Company;

pub mod geopolitics;
pub use geopolitics::{Act, Army, War};

pub mod history;

pub mod lanes;

pub mod power;
pub use power::PowerKind;
