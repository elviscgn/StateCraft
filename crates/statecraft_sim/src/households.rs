//! What households buy each day.
//!
//! Necessities are fixed per resident: a food ration spread over the food goods,
//! clothing, cooking fuel and basic tools. Food not found in one form is sought as
//! bread (the staple), so a country without a creamery eats bread instead of
//! starving. Above a buffer of about a month of income, households spend a
//! thirtieth of their spare cash a day on manufactures in fixed value shares;
//! goods dearer than a share's budget are simply not bought that day, so cars and
//! smartphones arrive only as households grow richer.
use crate::*;

/// Food units per 10,000 residents a day, by form (sums to 100: one unit per hundred).
pub const FOOD: [(Good, u32); 8] = [
    (Good::Vegetables, 15),
    (Good::ProcessedMeat, 10),
    (Good::Milk, 10),
    (Good::Fruit, 10),
    (Good::CookedFish, 5),
    (Good::Cheese, 5),
    (Good::PackagedMeals, 5),
    // Last: it also absorbs whatever the other forms could not supply.
    (Good::Bread, 40),
];
/// Shares (percent) of discretionary spending by good.
pub const DISCRETIONARY: [(Good, Money); 11] = [
    (Good::Clothing, 12),
    (Good::Furniture, 12),
    (Good::Pharmaceuticals, 12),
    (Good::HouseholdAppliances, 12),
    (Good::Petrol, 10),
    (Good::Smartphones, 10),
    (Good::Cars, 10),
    (Good::Computers, 8),
    (Good::Bicycles, 6),
    (Good::Tools, 4),
    (Good::PackagedMeals, 4),
];
/// The basic basket per 100 residents, for the consumer price index.
pub const BASKET: [(Good, u32); 4] = [
    (Good::Bread, 4),
    (Good::Vegetables, 1),
    (Good::Clothing, 1),
    (Good::Tools, 1),
];

/// Necessities per day: food, a garment per 400 residents, LPG per 600 and a
/// tool per 2,000.
pub fn basic_needs(residents: u32) -> Inventory {
    let mut need = Inventory::default();
    let mut food = 0;
    let total = residents.div_ceil(100);
    for (g, per) in FOOD {
        let n = (u64::from(residents) * u64::from(per) / 10_000) as u32;
        need[g] = n;
        food += n;
    }
    need[Good::Bread] += total.saturating_sub(food);
    need[Good::Clothing] = residents.div_ceil(400);
    need[Good::Lpg] = residents.div_ceil(600);
    need[Good::Tools] = residents.div_ceil(2_000);
    need
}

/// Prototype fixtures retain the original tool basket alongside their short recipes.
pub(crate) fn basic_needs_on(residents: u32, map: MapKind) -> Inventory {
    let mut need = basic_needs(residents);
    if map == MapKind::Prototype {
        need[Good::Tools] = residents.div_ceil(500);
    }
    need
}

pub fn is_food(g: Good) -> bool {
    FOOD.iter().any(|(f, _)| *f == g)
}

/// Daily purchases in order: food (bread last), then the other goods. On the
/// prototype maps households buy only food and tools.
pub fn needs(
    residents: u32,
    cash: Money,
    wages: Money,
    prices: &PerGood<Money>,
    discretionary: bool,
) -> Vec<(Good, u32)> {
    let mut need = basic_needs(residents);
    if !discretionary {
        // Preserve the small prototype's original basket.
        let food = residents.div_ceil(100);
        return vec![(Good::Bread, food), (Good::Tools, residents.div_ceil(500))];
    }
    // Manufactured necessities are bought for their base cost when dear, rather
    // than at any price for a fixed amount.
    for g in [Good::Tools, Good::Clothing, Good::Lpg] {
        let (base, price) = (g.base_price(), prices[g].max(1));
        if price > base {
            need[g] = (Money::from(need[g]) * base / price) as u32;
        }
    }
    let basket: Money = Good::ALL
        .iter()
        .map(|g| Money::from(need[*g]) * prices[*g])
        .sum();
    let buffer = (basket + wages.max(0)) * 30;
    let spare = (cash - buffer).max(0) / 30;
    for (g, share) in DISCRETIONARY {
        let units = spare * share / 100 / prices[g].max(1);
        need[g] += units.min(Money::from(u32::MAX / 4)) as u32;
    }
    let mut out: Vec<(Good, u32)> = FOOD.iter().map(|(g, _)| (*g, need[*g])).collect();
    out.extend(
        Good::ALL
            .iter()
            .filter(|g| !is_food(**g) && need[**g] > 0)
            .map(|g| (*g, need[*g])),
    );
    out
}
