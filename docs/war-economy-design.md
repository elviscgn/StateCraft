# War and economy design (draft, 9 November 2026)

**Status: design record. Only the small war test described under Plan is implemented; everything else is still a proposal.** The mechanics are inspired
by the build-up-and-salvage loop and ground-point battles the design owner enjoyed in
WarEra, adapted to whole countries in a single-player simulation. StateCraft keeps its
own world, names, art and rules. Numbers marked *(starting point)* have not been tested.

## The idea

**Steel is stored power.** In peace it goes into factories, where it earns. In war it
comes back out and becomes guns. Build on the ground, command on the map: the factories
you place by hand are what you are risking when a province is attacked.

The goal is to be able to conquer the world, and to fear being conquered if you slack
off. Selling arms to whoever is fighting is a valid way to get rich along the way.

## Posture comes from points

There is no labelled Eco Mode or War Mode, and no switch. A country spends national
skill points across economic and military skills, and that allocation is its posture.

- This builds on the existing system in `progress.rs`: ten national skills and a
  360-day respec cooldown.
- Bonuses need to be much stronger, so all-military and all-economy feel like different
  countries. Attack is currently only 5% per level.
- New players get one free reset that does not start the cooldown.

## Steel economy

- Every factory upgrade costs **steel only**. Cash is spent buying the steel.
- Each level costs more than the last, so high levels act like savings with a small
  return. First levels need about 30 to 80 steel *(starting point)*, against 6 today.
- Downgrading is one level at a time and returns **80% of that level's steel**, and no
  cash. The last level can be removed too.
- Dismantling is available at any time, not only in war.
- Foreign investors and Industrial Parks are removed for every country, so a country's
  factories are its own to dismantle.
- War bonds and war tax draw on household savings, at a cost to stability. Households
  held about 85% of the player's money in a day 2302 save.

## Markets and items

One market sells everything: food, ammunition, tanks and jets.

An item earns its place only if **someone keeps needing to buy it**. Three ladders come
off the steel spine: food, consumer goods that wear out, and war goods burned in combat.

- Remove: Cement, Concrete, Railway Tracks, Military Trucks.
- Review the rest after the war test. The likely total is 50 to 70 items, down from 112.
- Show plain item counts ("6 Steel"), not kilotonnes. Rescale prices and use an in-game
  currency instead of billions of dollars.

## Map

- A node is simply a province. Taking it takes everything in it.
- Merge 1,418 provinces into about **200 to 250** large ones.
- Grow from 34 to about **60 to 80 countries**, mostly by splitting the largest blocs.
  Countries have up to about 5 provinces. Zanzibar remains a single island province.
- Each province has about 3 chosen connections. A designed network is needed, because
  ordinary borders average 5 to 6 neighbours however large the regions are.
- Sea routes count as connections, and are harder to attack across.

## War

### The race to 320

Every provincial battle is a race to **320 ground points**. Points are scores, not
health, territory percentages or a shared tug-of-war.

- Each game day is one combat round.
- Only the side that deals more damage earns ground that day. A tie earns none.
- Ground awarded scales with the intensity of the day. Thresholds need balancing.
- Both sides can lose troops and equipment, even though only one gains ground.
- Attacker reaches 320: the province is occupied. Defender reaches 320: assault repelled.
- There is no set duration, and no random swing. If you are weak, you are weak; supply
  is what evens fights out. Damage is roughly force × equipment × supply.

### Reaching a battle

- Attack any enemy province connected to one you hold. Several battles can run at once.
- Tanks fight over land. Warships make coastal assaults, which are hard.
- Troops are stationed at **military bases** and fight in provinces connected to them.
- Bases cost steel, take time to build and can be dismantled.
- A repelled attacker waits about 60 game days *(starting point)* before retrying that
  province. The defender can counterattack.

### Supplies

| Supply | Effect |
|---|---|
| Ammunition | Deals damage |
| Food and medicine | Heals troops. People still need food too |
| Fuel | Moves tanks, ships and jets |

War consumption needs raising so that it drives real orders worldwide.

### Winning and losing ground

- Occupation is not automatic annexation. Freshly occupied provinces can rebel.
- Captured factories are **damaged but become yours**, which creates demand for steel.
- Losing your capital makes your damage collapse, by 50% or more *(starting point)*.
  Moving a capital takes about 90 days *(starting point)*. Capitals are heavily fortified.

### Last Stand and game over

When a country is down to its last province, a countdown starts, about 360 game days
*(starting point)*, once per war. Nobody can attack that province until it ends. The
final battle then decides it. Losing your last province is **game over**, though you can
reload a save. AI countries get the same Last Stand. New countries have an early grace
period, and warnings always come first.

### Tiers and jets

| Tier | Workforce skills | Military gear |
|---|---|---|
| Basic | Any | Divisions with bought weapons and ammunition |
| Industrial | 30% | Make your own weapons and ammunition |
| Advanced | 50% | Armoured cars, artillery, tanks, warships |
| Frontier | 75% | Drones, missiles, air defence, jets |

One jet unit is **one squadron**, very expensive and late game, and deals the most
damage in the game: about 10 divisions' worth at around $500M *(starting point, before
rescaling)*. Today one unit can list at $9.5B while counting for only 2 divisions.

### Commanding

The player acts like a general: declare war, launch an attack, commit tanks, order jet
strikes and buy weapons. Individual units are not moved by hand. While one of your
battles is running, the game slows to about **2 seconds per day**.

The battle screen shows both scores, a clear 320 goalpost, how far each side is from it,
and the last round's winner, damage and ground awarded. It must not look like remaining
health or imply that 318 points means 99% of a province is held.

### AI

AI is **fun to beat**, not humanlike. There is no chat. Countries have clear styles you
can learn and counter, show their build-ups, fight back, punish weak and wealthy
targets, and play by the same economic rules with no free resources. There are no
blockades. Wars should be common enough that someone is always buying.

## Conflicts with today's code

- AI countries can never declare war on the player: `rivals` in `geopolitics.rs`
  requires both sides to be AI, and war targets need a land border.
- Idle unmaintained factory levels are scrapped after a year, which would destroy
  savings held in factories.
- `Command::Demolish` returns nothing, and private levels cannot be demolished.
- Combat runs every 10 days and transfers provinces directly, without occupation.
- Each province allows one construction project, which is tight with fewer provinces.
- Mass dismantling could flood steel in mid-war, so war demand must exceed salvage.
- Prices have swung from ceiling to floor (bread $1,100, $4,400, $250 per tonne).
- More countries raises relation storage from 1,156 pairs to about 4,900.

## Plan

**First, a small war test on the current map.** 320-point daily battles, attacks across
connected provinces and sea routes, bases with stationed troops, the battle screen, the
slower war clock, a basic AI that attacks the player and fights back, and the Last
Stand. Then play it. If it is not fun, change the idea before the big rebuild.

**If it is fun, rebuild in this order:**

1. Steel-only upgrades and salvage
2. Remove investors and parks (done; AI countries keep their domestic companies, and in the led country only the leader builds)
3. Cut items and switch to plain counts (plain counts and per-item dollar prices are in the UI; the item cut and in-game currency are not)
4. Merge provinces and add countries
5. AI rival styles
6. Jets and the top tier

Merging provinces and adding countries creates a new world, so old saves will not carry
over at that stage.

## What the war test includes

Ruleset `earth-provincial-12` adds daily 320-point battles, attack routes over land and
by sea, military bases with stationed divisions, a repelled-attack cooldown, the capital
damage penalty, the Last Stand, AI invasions of the player after 1,080 days, game over
and a slower game clock during the player's battles. Battles appear as markers on the
map, live trackers at the screen edge and a slide-in detail card (`battle_hud.rs`).

Deliberately not in the test: steel-only upgrades and salvage, stronger skill bonuses,
occupation and rebellion (a won province transfers at once), damage to captured
factories, food healing, raised war consumption, the map and country rebuild, AI rival
styles or bases, and squadron-scale jets. Balance is untested beyond automated checks.

### Steel ladder (built 9 November)

On Earth, the first works of a type keeps its old materials and cash fee. Every further
level costs steel only: 30, 40, 60 or 80 by tier, rising half a step per level. Farms
past level 3 also need one agricultural machine until the item cull. Downgrading is
immediate, returns 80% of that level's steel to the state stockpile and no cash, and can
remove the last level (Basic first works contain no steel). Company-owned levels cannot
be downgraded yet. State levels scrapped through neglect also return 80%. In a 5-year
run, construction bought 332,125 steel and factory levels grew 35%, but steel still
traded at 4 to 6 against a base of 16, so this alone does not cure the glut.

### Individual attacks (built 9 November)

Battles the player is part of are fought attack by attack: each weapon type fires up to
three salvos a day from a repeatable draw (15% miss, 75% hit at 70 to 130%, 10% critical
at 250%), averaging the old daily total. Other battles keep the daily total; the feed divides it across weapons
by contribution. `battle_feed.rs` shows each side in its own lane, for the player's wars and
the opened war card.

### Fighting by hand (built 9 November)

The player's army deals no damage unless told to. Each FIGHT click is one attack: twelve
clicks equal a full day's damage, up to 24 clicks a round, and one ammunition is used per
four clicks. An auto-fight budget of 3, 7 or 30 days at full or half power fights
unattended, using up to three ammunition a day. AI armies always fight.

A country can attack only one province at a time, across all its wars.

A hotbar picks the weapon each click fires. Punch runs from 60% of a twelfth of a day's
damage for rifles to 300% for jets. Heavy weapons wear out through use: one unit per
8 to 40 clicks, and one per click for missiles. Enemy attacks never destroy equipment.

### Playtest changes (9 November)

After the first playthrough: ground is capped at 4 a day, so a province takes at least
80 days. Peacetime days run at 1 per second at 1×. The AI now gives 120 days' notice
before invading, and only invades for a reason: sworn enemy (relations -50 or lower),
a disputed border, or a player with $250M and under half its possible army. A trade
agreement, an alliance or relations of +30 prevent it, including during the notice.
Without a sworn grudge, an army over 4× the player's manpower limit will not attack. A
clearly winning enemy refuses the player peace, however long the war has run. The
120 days, $250M and 4× are starting points.

Not yet built from that playthrough: dropping the word "division" for gear × skill
points, stronger skill bonuses, and the larger world of at least double the countries.

## Still open

- Whether the very largest countries may exceed 5 provinces.
- Whether a separate Arsenal building should allow rent-free weapons storage.
- Whether salvage offers a one-click "sell it all" as well as materials.
- How much to raise war consumption, and exact ground-per-day thresholds.
- Which items beyond the four named above are cut.

## Arsenal instead of troops

On Earth the player no longer raises troops. Weapons bought into the state stockpile move
into the arsenal the next day, with no cap, wages or workers taken. Old saves get three
rifles back per division. Battle strength adds up the arsenal, Mobilisation makes rifles
count for more, and a click multiplies that strength by the punch of the weapon in hand.
Weapons wear out through clicks and auto-fight only, and enemies never destroy them.

AI armies are still abstract divisions that recruit, draw pay and suffer casualties, and
they appear as a Power number. Output from the player's own weapon plants goes to market
and must be bought like any other stock.

## Upgrading in place

Upgrades now take effect the moment they are paid for, and a project elsewhere in the
province does not hold them up. Power plants upgrade the same way: 24 MW for steel alone,
at a flat 60 steel however many the province runs *(starting point)*. A building's shown worth is
the materials in its levels at today's prices; it is a display and does not add to GDP.

Upgrade adds a production line inside the building that was clicked. In the simulation
each line is still its own plant unit with its own stock and batches, but
`PlantFreight::annexes` makes it share its building's routes, so road capacity is shared
too. The layout marks it by placing a second record on the same spot, which is not drawn
or selectable. Downgrading still removes the province's newest level, which may belong
to a different building of that kind.
