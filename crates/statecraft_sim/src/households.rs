//! What households buy each day.
//!
//! Necessities are fixed per resident: a food ration spread over the food goods,
//! clothing, cooking fuel and basic tools. Food not found in one form is sought as
//! bread (the staple), so a country without a creamery eats bread instead of
//! starving. On Earth households spend from their usual income ([`spending`]):
//! after necessities, the rest goes to services and manufactures in the
//! proportions the country's labour force works in them, and manufactures in
//! fixed value shares; dear goods are saved up for, so cars and smartphones
//! arrive only as households grow richer.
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
pub const DISCRETIONARY: [(Good, Money); 12] = [
    (Good::Clothing, 12),
    (Good::Furniture, 12),
    (Good::Pharmaceuticals, 8),
    (Good::MedicalSupplies, 4),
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

/// Whether households buy `g` from their discretionary budget.
pub fn is_discretionary(g: Good) -> bool {
    DISCRETIONARY.iter().any(|(d, _)| *d == g)
}

/// Days of income households aim to hold as savings.
pub const SAVINGS_DAYS: Money = 30;

/// Total consumer spending today: usual income, plus a ninetieth of savings
/// above (or minus a ninetieth of the shortfall below) a cushion of
/// [`SAVINGS_DAYS`] of income. Spending follows income rather than the cash
/// stock, so a money stock of any size circulates; the cushion keeps saving
/// from accumulating without bound or spending from running savings dry.
/// Households do not save beyond the cushion: with no lender to pass savings to
/// investors, a permanent saving rate would only withdraw demand (the paradox of
/// thrift) until the economy shrank to fit it.
/// Without an income record (a fresh or legacy world) a thirtieth of cash stands in.
pub fn spending(income: Money, cash: Money) -> Money {
    let cash = cash.max(0);
    let income = if income > 0 {
        income
    } else {
        cash / SAVINGS_DAYS
    };
    (income + (cash - income * SAVINGS_DAYS) / 90).clamp(0, cash)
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

/// Days of a good's discretionary share a purchase plan can hold.
pub const PLAN_DAYS: Money = 30;

/// A purchase plan is an intention backed by existing savings, in hundredths of
/// a Crown, not another money account. Rebase it against actual available cash
/// daily; settlement still pays the real seller from household_cash.
pub fn planned_needs(
    residents: u32,
    cash: Money,
    budget: Money,
    prices: &PerGood<Money>,
    discretionary: bool,
    plans: &mut PerGood<Money>,
) -> Vec<(Good, u32)> {
    if !discretionary {
        return needs(residents, cash, 0, prices, false);
    }
    let mut out = needs(residents, 0, 0, prices, true);
    // Saved-up intentions never exceed what households actually hold.
    let capacity = cash.max(0) * 100;
    let total: Money = plans.iter().sum();
    if total > capacity {
        for value in plans.iter_mut() {
            *value = (i128::from(*value) * i128::from(capacity) / i128::from(total)) as Money;
        }
    }
    let held: Money = plans.iter().sum();
    let daily = budget.max(0).min((capacity - held).max(0) / 100);
    for (g, share) in DISCRETIONARY {
        // A plan saves up for one unit, or holds at most [`PLAN_DAYS`] of the
        // good's share. Uncapped, a good that could not be had drew its share
        // for years: Eastasia's households set $4.8T, nearly all their cash,
        // aside for packaged meals, which left no room for any new budget.
        let cap = (daily * share * PLAN_DAYS).max(prices[g].max(1) * 100);
        plans[g] = (plans[g] + daily * share).min(cap);
        let units = (plans[g] / (prices[g].max(1) * 100)).min(Money::from(u32::MAX / 4)) as u32;
        if let Some((_, q)) = out.iter_mut().find(|(good, _)| *good == g) {
            *q += units;
        } else {
            out.push((g, units));
        }
    }
    out
}

pub fn settle_plan(plans: &mut PerGood<Money>, good: Good, bought: u32, basic: u32, price: Money) {
    let spent = Money::from(bought.saturating_sub(basic)) * price * 100;
    plans[good] = plans[good].saturating_sub(spent).max(0);
}

#[cfg(test)]
mod purchase_plan_tests {
    use super::*;
    #[test]
    fn spending_follows_income_and_closes_gaps_to_the_savings_cushion() {
        // At the cushion households spend exactly their income: no hoarding.
        assert_eq!(spending(1_000, 1_000 * SAVINGS_DAYS), 1_000);
        // Above it they run savings down, below it they rebuild them.
        assert!(spending(1_000, 60_000) > 1_000);
        assert!(spending(1_000, 10_000) < 1_000);
        // Never more than they hold, never negative.
        assert_eq!(spending(1_000_000, 500), 500);
        assert_eq!(spending(1_000, -5), 0);
        // Without an income record a thirtieth of savings stands in.
        assert_eq!(spending(0, 3_000), 100);
    }

    #[test]
    fn expensive_purchases_accumulate_real_savings_instead_of_rounding_to_zero() {
        let prices = *crate::goods::base_prices();
        let mut plans = PerGood::default();
        let mut ordered = false;
        for _ in 0..180 {
            let orders = planned_needs(220, 100_000, 100_000 / 30, &prices, true, &mut plans);
            if orders.iter().any(|(g, q)| *g == Good::Computers && *q > 0) {
                ordered = true;
                break;
            }
        }
        assert!(
            ordered,
            "a computer must become affordable over several daily budgets"
        );
        let before = plans[Good::Computers];
        settle_plan(&mut plans, Good::Computers, 1, 0, prices[Good::Computers]);
        assert_eq!(
            before - plans[Good::Computers],
            prices[Good::Computers] * 100
        );
        let _ = planned_needs(220, 0, 0, &prices, true, &mut plans);
        assert!(
            plans.iter().all(|v| *v == 0),
            "lost cash cancels unfunded intentions"
        );
    }
    #[test]
    fn a_good_nobody_sells_does_not_lock_up_the_whole_budget() {
        let prices = *crate::goods::base_prices();
        let mut plans = PerGood::default();
        let (cash, budget) = (10_000_000, 10_000);
        // Packaged meals are never found, so nothing is ever settled for them.
        for _ in 0..3_000 {
            let _ = planned_needs(100, cash, budget, &prices, true, &mut plans);
        }
        let share = DISCRETIONARY
            .iter()
            .find(|(g, _)| *g == Good::PackagedMeals)
            .unwrap()
            .1;
        assert!(plans[Good::PackagedMeals] <= budget * share * PLAN_DAYS);
        assert!(
            plans.iter().sum::<Money>() < cash * 100 / 2,
            "room is left for new spending"
        );
        // Clothing bought today still gets today's share.
        let orders = planned_needs(100, cash, budget, &prices, true, &mut plans);
        assert!(orders.iter().any(|(g, q)| *g == Good::Clothing && *q > 0));
    }
    #[test]
    fn planned_value_never_exceeds_available_cash_and_subcredits_are_kept() {
        let prices = *crate::goods::base_prices();
        let mut plans = PerGood::default();
        for day in 0..90 {
            let cash = if day < 45 { 100_000 } else { 1_000 };
            let _ = planned_needs(100, cash, 0, &prices, true, &mut plans);
            assert!(plans.iter().all(|v| *v >= 0));
            assert!(plans.iter().sum::<Money>() <= cash * 100);
        }
    }
}
