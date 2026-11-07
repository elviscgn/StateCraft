//! Player-built plants drawn as distinct sites from the CC0 Kenney kits: each
//! industry gets a layout that says what it makes (smelters with stacks, refineries
//! with tank farms, vehicle plants with finished vehicles in the yard, ...). Purely
//! visual; the simulation's capacity is unchanged.
use statecraft_sim::{Good, Industry, Source};

/// One placed piece: model key (`k:` = prototype model, else a kit key), offset
/// along/across the site in ground units, extra yaw, scale and lift.
pub type Piece = (&'static str, f32, f32, f32, f32, f32);

const R: f32 = std::f32::consts::FRAC_PI_2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    Crops,
    Orchard,
    Ranch,
    Forestry,
    Fishery,
    Mine,
    Quarry,
    Wells,
    Refinery,
    Smelter,
    Materials,
    FoodPlant,
    Machinery,
    Electronics,
    Consumer,
    EnergyKit,
    Rail,
    Vehicles,
    Shipyard,
    Aerospace,
    Arsenal,
}

pub fn site(i: Industry) -> Site {
    use Good::*;
    match i.output() {
        Wheat | Maize | Vegetables | Soybeans | Cotton => Site::Crops,
        Fruit => Site::Orchard,
        Livestock | Milk => Site::Ranch,
        TimberLogs => Site::Forestry,
        Fish => Site::Fishery,
        Limestone | Sand | SilicaQuartz | PhosphateRock => Site::Quarry,
        CrudeOil | NaturalGas => Site::Wells,
        Petrol | Diesel | JetFuel | Lpg | Lubricants | Plastics | IndustrialChemicals
        | IndustrialAcids | Fertiliser | MiningExplosives | LithiumSalts | NuclearFuel
        | Pharmaceuticals => Site::Refinery,
        CrudeIron | Steel | RefinedCopper | Aluminium | RefinedNickel | RareEarthOxides
        | AerospaceAlloys => Site::Smelter,
        Cement | Concrete | Glass | Lumber => Site::Materials,
        Bread | Flour | CookedFish | ProcessedMeat | Cheese | CookingOil | AnimalFeed
        | PackagedMeals => Site::FoodPlant,
        SiliconWafers | Semiconductors | CircuitBoards | Batteries | Sensors | RadioEquipment
        | ComputingModules | PowerElectronics | TelecomEquipment | Avionics | Computers
        | Smartphones => Site::Electronics,
        Textiles | Clothing | Furniture | HouseholdAppliances | MedicalSupplies => Site::Consumer,
        ElectricalCables | Transformers | Generators | SolarPanels | WindTurbines => {
            Site::EnergyKit
        }
        RailwayTracks | IndustrialPipes | Locomotives | FreightWagons => Site::Rail,
        Bicycles | Cars | Buses | FreightTrucks => Site::Vehicles,
        CargoShips | Warships => Site::Shipyard,
        JetEngines | CargoAircraft | FighterJets | MilitaryDrones | Missiles
        | AirDefenceSystems => Site::Aerospace,
        InfantryWeapons | Ammunition | MilitaryTrucks | ArmouredCars | Artillery | Tanks => {
            Site::Arsenal
        }
        _ => match i.source() {
            Source::Deposit(_) => Site::Mine,
            Source::Quarry => Site::Quarry,
            Source::Land => Site::Crops,
            Source::Works => Site::Machinery,
        },
    }
}

/// The site's pieces. Scales follow the decorative industry in `props`.
pub fn pieces(site: Site, output: Good) -> Vec<Piece> {
    let mut v: Vec<Piece> = match site {
        Site::Crops => {
            let mut v = Vec::new();
            for r in 0..3 {
                for c in 0..3 {
                    v.push((
                        "k:wheat",
                        (r as f32 - 1.) * 0.05,
                        (c as f32 - 1.) * 0.05,
                        0.,
                        0.032,
                        0.,
                    ));
                }
            }
            v.push(("car/tractor", 0.09, 0.06, 0., 0.026, 0.));
            v
        }
        Site::Orchard => {
            let mut v = Vec::new();
            for r in 0..3 {
                for c in 0..4 {
                    v.push((
                        "suburban/tree-small",
                        (c as f32 - 1.5) * 0.035,
                        (r as f32 - 1.) * 0.035,
                        0.,
                        0.04,
                        0.,
                    ));
                }
            }
            v.push(("car/tractor", 0.1, 0.0, R, 0.026, 0.));
            v
        }
        Site::Ranch => vec![
            ("suburban/building-type-l", -0.06, -0.04, 0., 0.055, 0.),
            ("suburban/fence-2x3", 0.02, -0.06, 0., 0.03, 0.),
            ("suburban/fence-2x3", 0.07, -0.06, 0., 0.03, 0.),
            ("suburban/fence-2x3", 0.02, 0.07, 0., 0.03, 0.),
            ("suburban/fence-2x3", 0.07, 0.07, 0., 0.03, 0.),
            ("suburban/fence-2x3", 0.105, 0.005, R, 0.03, 0.),
            ("industrial/detail-tank", -0.07, 0.05, 0., 0.04, 0.),
            ("car/tractor", -0.01, 0.03, R, 0.026, 0.),
        ],
        Site::Forestry => vec![
            ("suburban/tree-large", -0.07, -0.05, 0., 0.05, 0.),
            ("suburban/tree-large", -0.03, -0.08, 0.5, 0.05, 0.),
            ("suburban/tree-large", 0.02, -0.06, 1., 0.05, 0.),
            ("suburban/tree-small", 0.06, -0.08, 0., 0.05, 0.),
            ("suburban/tree-large", -0.08, 0.0, 2., 0.05, 0.),
            ("train/train-carriage-lumber", 0.03, 0.04, 0., 0.04, 0.),
            (
                "train/train-carriage-flatbed-wood",
                0.03,
                0.09,
                0.,
                0.04,
                0.,
            ),
            ("car/truck-flat", -0.04, 0.06, R, 0.028, 0.),
        ],
        Site::Fishery => vec![
            ("industrial/building-h", 0.0, -0.02, 0., 0.06, 0.),
            ("industrial/detail-tank", 0.07, -0.03, 0., 0.035, 0.),
            ("car/truck", -0.07, 0.04, R, 0.026, 0.),
            ("watercraft/boat-fishing-small", 0.0, 0.14, 0., 0.011, 0.),
            ("watercraft/boat-fishing-small", 0.06, 0.16, 0.4, 0.011, 0.),
        ],
        Site::Mine => vec![
            ("k:rock", -0.04, -0.02, 0., 0.05, 0.),
            ("k:rock", 0.0, 0.03, 1., 0.06, 0.),
            ("k:rock", 0.04, -0.03, 2., 0.05, 0.),
            ("industrial/building-s", -0.09, 0.06, 0., 0.065, 0.),
            ("car/tractor-shovel", 0.08, 0.03, 0.5, 0.03, 0.),
            ("train/train-carriage-dirt", 0.04, 0.09, 0., 0.04, 0.),
            ("car/truck-flat", 0.09, -0.06, 2., 0.028, 0.),
        ],
        Site::Quarry => vec![
            ("k:rock", -0.05, 0.0, 0., 0.04, 0.),
            ("k:rock", 0.0, -0.03, 1., 0.045, 0.),
            ("k:rock", 0.05, 0.02, 2., 0.04, 0.),
            ("car/tractor-shovel", 0.08, -0.05, 0.5, 0.03, 0.),
            ("car/truck-flat", -0.08, 0.06, R, 0.028, 0.),
            ("watercraft/cargo-pile-b", 0.0, 0.07, 0., 0.02, 0.),
        ],
        Site::Wells => vec![
            ("industrial/detail-tank-large", -0.05, -0.04, 0., 0.042, 0.),
            ("industrial/detail-tank-large", 0.0, -0.04, 0., 0.042, 0.),
            ("industrial/detail-tank-large", 0.05, -0.04, 0., 0.042, 0.),
            ("industrial/chimney-small", -0.06, 0.05, 0., 0.05, 0.),
            ("industrial/chimney-small", 0.06, 0.05, 0., 0.05, 0.),
            ("train/train-carriage-tank", 0.0, 0.07, 0., 0.04, 0.),
        ],
        Site::Refinery => vec![
            ("industrial/building-n", -0.05, -0.04, 0., 0.075, 0.),
            ("industrial/detail-tank-large", 0.05, -0.06, 0., 0.042, 0.),
            ("industrial/detail-tank-large", 0.09, -0.02, 0., 0.042, 0.),
            ("industrial/detail-tank-large", 0.05, 0.02, 0., 0.042, 0.),
            ("industrial/chimney-medium", -0.09, 0.04, 0., 0.06, 0.),
            ("industrial/detail-tank", -0.03, 0.06, 0., 0.04, 0.),
            ("train/train-carriage-tank-large", 0.04, 0.09, 0., 0.04, 0.),
        ],
        Site::Smelter => vec![
            ("industrial/building-e", 0.0, -0.03, 0., 0.085, 0.),
            ("industrial/chimney-large", -0.08, -0.06, 0., 0.07, 0.),
            ("industrial/chimney-large", -0.08, 0.0, 0., 0.07, 0.),
            ("industrial/detail-tank", 0.08, -0.04, 0., 0.05, 0.),
            ("train/train-carriage-coal", 0.0, 0.08, 0., 0.04, 0.),
            ("train/train-carriage-flatbed", 0.07, 0.08, 0., 0.04, 0.),
        ],
        Site::Materials => vec![
            ("industrial/building-s", -0.03, -0.03, 0., 0.075, 0.),
            ("industrial/chimney-basic", 0.06, -0.06, 0., 0.065, 0.),
            ("industrial/detail-tank", 0.07, 0.0, 0., 0.045, 0.),
            ("watercraft/cargo-pile-a", -0.06, 0.07, 0., 0.02, 0.),
            ("watercraft/cargo-pile-b", 0.0, 0.07, 1., 0.02, 0.),
            ("car/truck-flat", 0.07, 0.07, R, 0.028, 0.),
        ],
        Site::FoodPlant => vec![
            ("industrial/building-l", 0.0, -0.03, 0., 0.072, 0.),
            ("industrial/detail-tank", 0.07, -0.05, 0., 0.045, 0.),
            ("industrial/detail-tank", 0.07, 0.0, 0., 0.045, 0.),
            ("car/truck", -0.06, 0.06, R, 0.028, 0.),
            ("car/delivery", 0.0, 0.07, R, 0.028, 0.),
        ],
        Site::Machinery => vec![
            ("industrial/building-g", 0.0, -0.03, 0., 0.08, 0.),
            ("industrial/shipping-container-a", 0.07, 0.04, 0., 0.04, 0.),
            ("industrial/shipping-container-c", 0.07, 0.07, 0., 0.04, 0.),
            ("industrial/chimney-small", -0.08, -0.06, 0., 0.05, 0.),
            ("car/delivery", -0.05, 0.07, R, 0.028, 0.),
        ],
        Site::Electronics => vec![
            ("commercial/building-k", -0.02, -0.03, 0., 0.06, 0.),
            (
                "industrial/solar-panel-landscape-group",
                0.07,
                -0.04,
                0.,
                0.04,
                0.,
            ),
            (
                "industrial/solar-panel-landscape-group",
                0.07,
                0.0,
                0.,
                0.04,
                0.,
            ),
            ("car/sedan", -0.06, 0.06, R, 0.022, 0.),
            ("car/suv", -0.02, 0.06, R, 0.022, 0.),
            ("car/delivery-flat", 0.04, 0.065, R, 0.025, 0.),
            ("suburban/planter", -0.08, -0.07, 0., 0.05, 0.),
        ],
        Site::Consumer => vec![
            ("industrial/building-p", 0.0, -0.03, 0., 0.075, 0.),
            ("commercial/detail-awning-wide", 0.0, 0.025, 0., 0.06, 0.),
            ("car/delivery", -0.06, 0.07, R, 0.028, 0.),
            ("car/van", 0.0, 0.07, R, 0.024, 0.),
            ("industrial/shipping-container-b", 0.07, 0.06, 0., 0.04, 0.),
        ],
        Site::EnergyKit => vec![
            ("industrial/building-q", -0.02, -0.03, 0., 0.075, 0.),
            ("industrial/windmill-low", 0.08, -0.06, 0., 0.05, 0.),
            (
                "industrial/solar-panel-portrait-group",
                0.07,
                0.03,
                0.,
                0.04,
                0.,
            ),
            ("train/train-carriage-flatbed", -0.02, 0.08, 0., 0.04, 0.),
        ],
        Site::Rail => vec![
            ("industrial/building-t", 0.0, -0.04, 0., 0.08, 0.),
            ("train/railroad-rail-straight", -0.06, 0.07, R, 0.04, 0.),
            ("train/railroad-rail-straight", 0.0, 0.07, R, 0.04, 0.),
            ("train/railroad-rail-straight", 0.06, 0.07, R, 0.04, 0.),
            ("train/train-locomotive-b", -0.03, 0.07, R, 0.04, 0.005),
            ("train/train-carriage-box", 0.04, 0.07, R, 0.04, 0.005),
        ],
        Site::Vehicles => vec![
            ("industrial/building-r", 0.0, -0.04, 0., 0.08, 0.),
            ("car/sedan", -0.07, 0.04, R, 0.022, 0.),
            ("car/hatchback-sports", -0.035, 0.04, R, 0.022, 0.),
            ("car/suv", 0.0, 0.04, R, 0.022, 0.),
            ("car/taxi", 0.035, 0.04, R, 0.022, 0.),
            ("car/truck", -0.05, 0.08, R, 0.026, 0.),
            ("car/van", 0.01, 0.08, R, 0.024, 0.),
            ("car/delivery", 0.06, 0.08, R, 0.026, 0.),
        ],
        Site::Shipyard => vec![
            ("industrial/building-o", -0.04, -0.05, 0., 0.075, 0.),
            ("industrial/shipping-container-a", 0.05, -0.05, 0., 0.04, 0.),
            ("industrial/shipping-container-b", 0.05, -0.02, 0., 0.04, 0.),
            ("watercraft/boat-tug-b", 0.0, 0.14, 0., 0.012, 0.),
            ("watercraft/ship-cargo-c", 0.0, 0.2, 0., 0.024, 0.),
        ],
        Site::Aerospace => vec![
            ("industrial/building-t", -0.03, -0.03, 0., 0.09, 0.),
            ("industrial/building-j", 0.07, -0.04, 0., 0.06, 0.),
            ("industrial/detail-tank-large", 0.08, 0.04, 0., 0.035, 0.),
            ("car/truck-flat", -0.05, 0.07, R, 0.028, 0.),
            ("car/delivery-flat", 0.01, 0.07, R, 0.026, 0.),
        ],
        Site::Arsenal => {
            let mut v = vec![
                ("industrial/building-k", 0.0, -0.03, 0., 0.075, 0.),
                ("industrial/shipping-container-c", 0.07, 0.02, 0., 0.04, 0.),
                ("car/truck-flat", -0.05, 0.05, R, 0.028, 0.),
                ("car/truck", 0.0, 0.05, R, 0.028, 0.),
            ];
            for k in 0..5 {
                v.push((
                    "suburban/fence-2x3",
                    (k as f32 - 2.) * 0.042,
                    0.1,
                    0.,
                    0.03,
                    0.,
                ));
                v.push((
                    "suburban/fence-2x3",
                    (k as f32 - 2.) * 0.042,
                    -0.1,
                    0.,
                    0.03,
                    0.,
                ));
            }
            v
        }
    };
    // Vehicle plants show what they make in the yard.
    if site == Site::Vehicles && output == Good::Buses {
        v.push(("train/train-tram-modern", 0.0, 0.11, R, 0.02, 0.));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_industry_has_a_site_and_registered_pieces() {
        let kit: std::collections::BTreeSet<&str> = crate::kit::keys().collect();
        for i in Industry::ALL {
            let s = site(i);
            for (key, ..) in pieces(s, i.output()) {
                assert!(
                    key.starts_with("k:") || kit.contains(key),
                    "{i:?} uses unregistered model {key}"
                );
            }
        }
        // Distinct layouts, not five families.
        let kinds: std::collections::BTreeSet<_> = Industry::ALL
            .iter()
            .map(|i| format!("{:?}", site(*i)))
            .collect();
        assert!(kinds.len() >= 18, "{kinds:?}");
    }
}
