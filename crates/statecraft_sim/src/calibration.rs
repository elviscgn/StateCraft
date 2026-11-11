//! Real-world reference used to calibrate the catalogue.
//!
//! Every good is counted in **kilotonnes** (1 unit = 1,000 t). Recipes are mass
//! bills of materials, so this is the one unit under which their inputs and outputs
//! can be read physically. Prices are compared through [`USD_PER_CROWN`], chosen so
//! the staple grains (wheat, maize, animal feed) already sit at their world prices.
//!
//! The figures are rounded 2020s world averages assembled for calibration, not
//! statistics of any country, and nothing in the simulation reads them at run time.
use crate::Good;

/// One Crown expressed in US dollars when comparing model prices with the world.
pub const USD_PER_CROWN: u64 = 50_000;
/// Tonnes in one model unit.
pub const TONNES_PER_UNIT: u64 = 1_000;

/// Approximate world price of a good, US dollars per tonne.
pub const fn usd_per_tonne(g: Good) -> u64 {
    use Good::*;
    match g {
        Wheat => 250,
        Bread => 2_000,
        IronOre => 110,
        Steel => 700,
        Tools => 4_000,
        CopperOre => 2_000,
        Bauxite => 50,
        Coal => 120,
        CrudeOil => 550,
        NaturalGas => 350,
        Limestone => 15,
        Sand => 10,
        SilicaQuartz => 50,
        TimberLogs => 100,
        PhosphateRock => 150,
        LithiumOre => 1_000,
        NickelOre => 60,
        CobaltOre => 500,
        RareEarthOre => 500,
        UraniumOre => 150_000,
        Maize => 200,
        Vegetables => 800,
        Fruit => 1_000,
        Soybeans => 450,
        Cotton => 1_800,
        Livestock => 2_500,
        Fish => 2_000,
        Milk => 450,
        Flour => 400,
        CookedFish => 8_000,
        ProcessedMeat => 6_000,
        Cheese => 5_000,
        CookingOil => 1_200,
        AnimalFeed => 350,
        PackagedMeals => 5_000,
        CrudeIron => 450,
        RefinedCopper => 9_000,
        Aluminium => 2_400,
        RefinedNickel => 17_000,
        LithiumSalts => 15_000,
        RareEarthOxides => 50_000,
        AerospaceAlloys => 30_000,
        Cement => 100,
        Concrete => 50,
        Glass => 800,
        Lumber => 500,
        Petrol => 900,
        Diesel => 850,
        JetFuel => 850,
        Lpg => 600,
        NuclearFuel => 1_500_000,
        Lubricants => 2_500,
        Fertiliser => 400,
        IndustrialAcids => 150,
        IndustrialChemicals => 1_000,
        Plastics => 1_300,
        MiningExplosives => 700,
        MechanicalComponents => 2_000,
        MachineTools => 30_000,
        Engines => 20_000,
        Transmissions => 20_000,
        Pumps => 15_000,
        ElectricMotors => 12_000,
        IndustrialRobots => 60_000,
        AgriculturalMachinery => 20_000,
        Compressors => 15_000,
        IndustrialSpareParts => 10_000,
        SiliconWafers => 500_000,
        Semiconductors => 2_000_000,
        CircuitBoards => 100_000,
        Batteries => 20_000,
        Sensors => 300_000,
        RadioEquipment => 100_000,
        ComputingModules => 500_000,
        PowerElectronics => 100_000,
        TelecomEquipment => 100_000,
        Avionics => 1_000_000,
        Textiles => 4_000,
        Clothing => 20_000,
        Furniture => 2_000,
        HouseholdAppliances => 6_000,
        Computers => 100_000,
        Smartphones => 1_750_000,
        Pharmaceuticals => 50_000,
        MedicalSupplies => 10_000,
        ElectricalCables => 8_000,
        Transformers => 15_000,
        Generators => 15_000,
        SolarPanels => 8_000,
        WindTurbines => 12_000,
        RailwayTracks => 1_000,
        IndustrialPipes => 1_500,
        Bicycles => 13_000,
        Cars => 18_000,
        Buses => 20_000,
        FreightTrucks => 12_000,
        Locomotives => 25_000,
        FreightWagons => 4_000,
        CargoShips => 1_500,
        JetEngines => 2_000_000,
        CargoAircraft => 1_500_000,
        InfantryWeapons => 200_000,
        Ammunition => 10_000,
        MilitaryTrucks => 25_000,
        ArmouredCars => 80_000,
        Artillery => 150_000,
        Tanks => 140_000,
        Warships => 100_000,
        MilitaryDrones => 1_000_000,
        FighterJets => 6_000_000,
        Missiles => 1_500_000,
        AirDefenceSystems => 1_000_000,
    }
}

/// The world price of one model unit in Crowns, rounded, at least one.
pub fn reference_crowns(g: Good) -> u64 {
    (usd_per_tonne(g) * TONNES_PER_UNIT)
        .div_ceil(USD_PER_CROWN)
        .max(1)
}

/// Model base price divided by the world reference, in per mille.
pub fn price_ratio_permille(g: Good) -> u64 {
    u64::try_from(g.base_price()).unwrap_or(0) * 1_000 / reference_crowns(g)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints every good's distance from its world price. Run with
    /// `cargo test -p statecraft_sim calibration_report -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn calibration_report() {
        let mut rows: Vec<_> = Good::ALL
            .into_iter()
            .map(|g| (price_ratio_permille(g), g))
            .collect();
        rows.sort();
        for (r, g) in rows {
            println!(
                "{:24} model {:>7} world {:>7} ratio {:>5}.{:03}",
                g.name(),
                g.base_price(),
                reference_crowns(g),
                r / 1_000,
                r % 1_000
            );
        }
    }

    #[test]
    fn grains_anchor_the_crown() {
        for g in [Good::Wheat, Good::Maize, Good::AnimalFeed] {
            assert_eq!(price_ratio_permille(g), 1_000, "{}", g.name());
        }
    }
}

/// A quantity of model units (kilotonnes) for people to read, in tonnes:
/// `8` reads "8,000 t", `2_500` reads "2.5 million t".
pub fn tonnes(kt: u64) -> String {
    let t = kt.saturating_mul(1_000);
    if t >= 10_000_000 {
        let tenths = t / 100_000;
        if tenths.is_multiple_of(10) {
            format!("{} million t", tenths / 10)
        } else {
            format!("{}.{} million t", tenths / 10, tenths % 10)
        }
    } else {
        let digits = t.to_string();
        let mut out = String::new();
        for (i, ch) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(ch);
        }
        format!("{out} t")
    }
}

#[cfg(test)]
mod tonnes_tests {
    #[test]
    fn reads_kilotonnes_as_tonnes() {
        assert_eq!(super::tonnes(0), "0 t");
        assert_eq!(super::tonnes(8), "8,000 t");
        assert_eq!(super::tonnes(1_234), "1,234,000 t");
        assert_eq!(super::tonnes(10_000), "10 million t");
        assert_eq!(super::tonnes(25_400), "25.4 million t");
    }
}

/// Crowns shown as US dollars for player-facing messages, e.g. `$15.0M`.
pub fn usd(crowns: i64) -> String {
    let v = (crowns as f64 * USD_PER_CROWN as f64).abs();
    let sign = if crowns < 0 { "-" } else { "" };
    let body = match v {
        x if x >= 1e12 => format!("{:.2}T", x / 1e12),
        x if x >= 1e9 => format!("{:.2}B", x / 1e9),
        x if x >= 1e6 => format!("{:.2}M", x / 1e6),
        x if x >= 1e3 => format!("{:.1}k", x / 1e3),
        x => format!("{x:.0}"),
    };
    format!("{sign}${body}")
}
