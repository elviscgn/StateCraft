# Implicit state machines: audit (12 November 2026)

Read-only audit of `claude/train-snapback` at `db98269`. No source, save or
reference file was changed, and no tests were run; every finding comes from
reading the code. **CONFIRMED** means each step of the path was traced in the
source. It does not mean the path was reproduced in a running game. **SUSPECTED**
means the path is plausible, but at least one step depends on timing, data or
behaviour I did not trace to the end.

Line numbers refer to `db98269`.

## Contents

1. War, battle and army (`geopolitics.rs`)
2. Construction, plants and the ground layout
3. Trade: shipments, stockpile, import orders, sieges
4. App: clock, day worker, saves, intents, panels
5. Ranked risk table
6. Explicit types for the top five

---

## 1. War, battle and army

### 1.1 War

**States:** none → at war → ended by peace, surrender or elimination. Truces
are a separate list.

| Encoding | Where |
| --- | --- |
| `World::wars: Vec<War>`; whether a pair is at war is `war_between` (the first match) | `model.rs:640`, `geopolitics.rs:654` |
| `War { siege: Option<ProvinceId>, battles, cooldowns: Vec<(ProvinceId, u64)>, last_stands: Vec<(CountryId, u64)> }` | `geopolitics.rs:513-533` |
| `World::truces: Vec<(CountryId, CountryId, u64)>` | `model.rs:642` |

**Transitions:**
- Declare: `diplomacy(Act::DeclareWar)` pushes a war, plus one war per ally
  that joins (`geopolitics.rs:1145-1213`).
- Peace: `Act::Peace` calls `wars.remove(index)` and pushes a truce
  (`:1215-1227`).
- Surrender: `surrender` hands every remaining province to the holder, then
  removes all of the loser's wars (`:2204-2246`).
- Elimination: in `fight`, the loser's last province falls and all of its wars
  are removed (`:2557-2566`).

**Valid in the types but wrong in the game:**
- Two `War`s for the same pair. Nothing produces this today, because
  `DeclareWar` and the ally join both check `at_war`, but the load validator
  (`persistence.rs:458-476`) does not reject it. `war_between` would then
  silently use the first one.
- `Battle.attacker` or `Battle.defender` not matching the war's two sides. The
  validator does not check this.
- A war in which one side holds no provinces. See 1.6.

**Findings:**

- **W1. `War.siege` goes stale and blocks trade until the war ends. CONFIRMED.**
  - `siege` is set only when `capture` fails because cargo is still moving
    (`:2405-2407`). It is cleared only at the start of the next `capture` in the
    same war (`:2405`).
  - A battle can leave the list without a capture: the province changes owner
    some other way (`:2452`), the attacker is out of reach (`:2457-2467`), or a
    Last Stand begins (`:1801`). In each case `siege` keeps pointing at the
    province.
  - `World::besieged` treats `w.siege == Some(province)` as a siege (`:610`).
    So that province, possibly under a new owner, starts no trade, domestic
    dispatch or plant freight until another capture happens in that war or the
    war ends.
  - Example path: the attacker wins the ground race, the capture fails on cargo,
    and the next day the attacker loses its landing reach (warships worn out).
    The battle is called off and `siege` stays set.
  - The doc comment on `besieged` already says every won battle counts on its
    own, so `siege` is now a redundant cache.

- **W2. `fight()` skips a war after a `retain`. CONFIRMED.**
  - Surrender (`:2245`) and elimination (`:2564`) remove every war of the loser
    with `retain`, then `continue` without changing `index`.
  - If one of the removed wars sat before `index`, the following wars shift
    left, and the war that lands in the next slot is skipped for the day.
  - On a `WAR_TICK` day, the skipped war also misses `war_logistics`: no
    ammunition is drawn, no equipment wears out and nobody takes casualties for
    those ten days.
  - The result is still deterministic. It is a rules bug, not a desync.

- **W3. Truces are pruned only when peace is made. CONFIRMED, harmless.**
  `in_truce` filters on the day (`:228-232`), so expired entries do no harm.
  The list only grows between peace treaties.

### 1.2 Battle

**States:** open → fighting (`last = Some(round)`) → one of:
- at goal, waiting for capture;
- captured;
- repelled, which adds a cooldown;
- called off.

| Encoding | Where |
| --- | --- |
| `attacker_ground` and `defender_ground` as two `u16` counters; "at goal" is `attacker_ground >= GROUND_GOAL` | `:495-510`, `:2469` |
| `last: Option<Round>` | `:503` |
| `clicks` (today, not yet used) and `strikes` (the last round) | `:506-509` |
| Cooldowns, kept on `War` | `:529` |

**Valid in the types but wrong in the game:**
- Both counters at `GROUND_GOAL`. `fight` stops adding ground once the
  attacker is at goal (`:2491`), so this needs a hand-edited save.
- `clicks` on a battle the player is not part of. `click_strike` validates
  this; the save validator only checks the length.
- A battle whose province is not owned by its defender. It is dropped the next
  day (`:2452`).

**Findings:**

- **B1. A battle at goal keeps fighting. CONFIRMED, by design.**
  - While the capture is blocked by cargo, the battle still rolls damage and
    still accepts and fires player clicks. Each click uses real ammunition.
    Ground stays at 0 (`:2507`).
  - The battle HUD shows this as a siege (`battle_hud.rs:966`).
  - It is not a bug, but the "siege" state exists only as a comparison, in two
    places: the sim and the HUD.

- **B2. The one-battle-at-a-time rule is a scan across all wars. CONFIRMED.**
  - `launch_attack` searches `wars[*].battles` for the actor (`:1823-1829`) and
    exempts targets whose `capital_fell.is_some()`.
  - AI orders limit themselves to one battle per war (`:2262`), not one in total.
  - The rule is therefore different for the player and the AI. It is enforced
    only when a battle is launched, never as an invariant. See A1 for how stale
    capital state weakens it.

### 1.3 Last Stand

**States:** none → protected (`until > day`) → final battle due
(`until <= day`). An entry stays in the list after it expires, and its
presence is what means "final battle due".

| Encoding | Where |
| --- | --- |
| `War::last_stands: Vec<(CountryId, u64)>` | `:532` |
| Begin | `begin_last_stand`, `:1794-1807` |
| Blocks attacks | `attack_route`, `:1743-1752` |
| Final battle | `ai_orders`, `:2282-2287` |

**Findings:**

- **L1. A Last Stand protects only within one war. CONFIRMED.**
  - `begin_last_stand` removes battles only from `wars[index]` (`:1801`).
  - Suppose a country is fighting two separate attackers and drops to one
    province. If the second war already has a battle open on that province, the
    battle continues and can eliminate the country with no Last Stand in that
    war.
  - `launch_attack` starts a Last Stand for the second war only when a new
    attack is launched (`:1844-1851`).
- **L2. One Last Stand per country per war, ever. CONFIRMED.**
  - Entries are never removed. If the country retakes provinces and later falls
    back to one, `begin_last_stand` returns early (`:1796`), so there is no
    second Last Stand.
  - Meanwhile `final_battle` stays true for the rest of the war, so AI enemies
    attack whatever the odds even after the country has recovered.
  - This may be intended, but it is not documented.

### 1.4 Army: capital and surrender

**States:**
- no capital;
- capital held;
- capital lost on day F, which leads to one of:
  - retaken;
  - moved after `CAPITAL_MOVE_DAYS`;
  - for an AI, surrender at F + 30 while still at war with the holder.

| Encoding | Where |
| --- | --- |
| `Army::capital: Option<ProvinceId>` and `Army::capital_fell: Option<u64>` | `:348-352` |
| `surrender_day` (derived) | `:182-188` |
| `World::surrendering` (derived) | `:592-597` |
| Updated only by `update_capitals` | `:2168-2199` |

`update_capitals` is called only from `fight()`, for the two sides of each war
(`:2433-2434`). **No code clears or re-fixes the capital outside a war.**

**Valid in the types but wrong in the game:**
- `capital_fell = Some(_)` with no war in progress.
- `capital_fell = Some(_)` while the capital's owner is the country itself.
- `capital_fell = None` while someone else owns the capital.
- `capital = Some(p)` with `p` out of range: the validator does not check it,
  and `update_capitals` indexes `w.provinces[capital]` and would panic.

**Findings:**

- **A1. `capital_fell` outlives the war. CONFIRMED.**
  - A country that lost its capital and then made peace keeps
    `capital_fell = Some(F)` indefinitely (`Act::Peace`, `:1215-1227`, does not
    touch the army).
  - Consequence 1: `launch_attack`'s `broken(c)` exemption (`:1816-1819`) reads
    this stale value. A player who declares war on that country and orders
    several attacks in the same frame, before the next `step()` runs
    `update_capitals`, can open several battles at once.
  - Consequence 2: those battles are not cancelled once `update_capitals`
    clears the flag.
  - Consequence 3: for the same window, the Military page shows
    "<name> is surrendering · its regions are changing hands"
    (`play.rs:3291-3305`), because `surrender_day` is already in the past.

- **A2. A capital lost in peacetime starts the next war already fallen.
  CONFIRMED (rare).**
  1. `capital` is re-fixed by `largest(w)` after `CAPITAL_MOVE_DAYS`
     (`:2191-2194`). That province can be a conquest.
  2. If the conquest is later cut off, `return_cut_off` (`:930-957`) hands it
     back to its original owner Y during peace. `capital_fell` stays `None` and
     `capital` now names Y's province.
  3. On the first `fight()` tick of the country's next war,
     `capital_fell = Some(day)`.
  4. If that war is against Y, `surrendering` becomes true 30 days later. An AI
     then surrenders its whole country to Y without having lost a battle for
     its real seat.
  5. Against anyone else, it fights its first 90 days at
     `CAPITAL_LOST_DAMAGE` (50%).

- **A3. A country with no land keeps an army. SUSPECTED.**
  - After `return_cut_off` or `surrender` takes a country's last province, its
    wars may stay open (A2, and 1.6), and `army_upkeep` keeps paying its
    divisions from its treasury to its own households (`:1355-1376`).
  - Money is conserved, but the country lingers as a zombie.

### 1.5 Army: auto-fight

**States:** off → on (until day N, or until stopped) → expired.

| Encoding | Where |
| --- | --- |
| `Army::auto_fight: Option<AutoFight { until: u64, permille: u16 }>` | `:355`, `:426-431` |
| `until = u64::MAX` means "until stopped" | `:2147-2151` |

Three places decide whether the order is active, and they disagree:

| Reader | Test | Where |
| --- | --- | --- |
| `side_strikes` | `until >= day`; clears the field when it has expired | `:2044`, `:2057-2059` |
| `war_logistics` | `auto_fight.is_none()`, ignoring `until` | `:2319-2324`, `:2349` |
| Military page | `until > w.day` | `play.rs:2995` |

**Findings:**

- **F1. An expired order still wears out the arsenal. CONFIRMED.**
  - The field is cleared only inside `side_strikes`, which runs only while the
    player has a battle.
  - If the player's battle ends (captured or repelled) before `until`, and no
    new battle opens, the expired `Some(_)` stays.
  - Every `WAR_TICK` after that, `war_logistics` treats the player's arsenal as
    fighting. It wears out `COMBAT_WEAR × permille` of every weapon type
    although no battle is being fought.
- **F2. The UI and the sim disagree on the last day. CONFIRMED.**
  On day `until` the page reports auto-fight as off, but the sim still fights
  and spends ammunition.
- **F3. "Until stopped" survives peace. CONFIRMED, possibly intended.**
  The next war starts with auto-fight already on, spending ammunition from its
  first round. Peace does not mention or clear it.

### 1.6 Invasion warning

**States:** none → massing (`strikes` on day N) → war declared, or called off.

| Encoding | Where |
| --- | --- |
| `World::invasion_warning: Option<InvasionWarning>` (one slot for the whole world) | `model.rs:655` |
| Set | `geopolitics.rs:2803-2822` |
| Resolved | `:1005-1025` |

**Findings:**

- **I1. The warning is not tied to the war state. CONFIRMED, cosmetic.**
  - If the player declares war on the massing country first, the warning stays.
    On its day, `can_invade` fails because the player is already at war, and
    the news reports "<X> calls off its invasion" in the middle of a war with X.
  - The Military page hides the warning while at war (`play.rs:1601-1606`), so
    only the news line is wrong.
- **I2. Only one country can mass at a time. CONFIRMED, by design.**
  Another government's motive is ignored until the slot clears, and the slot
  is not tied to the attacker still existing.

### 1.7 Cut-off conquests

`World::cut_off` (`model.rs:652`) is recomputed in full every day by
`return_cut_off` (`:930-957`) and pruned as each province returns. It is a
derived cache that is saved, and it is rebuilt before it is read on every
step. **Low risk.**

---

## 2. Construction, plants and the ground layout

### 2.1 Sim-side construction

**States:** idle → building (`days_left`, state or private) → done.
The take-over path skips ahead to done.

| Encoding | Where |
| --- | --- |
| `Province::construction: Option<Construction { build, days_left: u16, investor: Option<CountryId> }>` (`investor: None` means a state project) | `model.rs:395-401`, `:430` |
| Timer | `construct` (`economy.rs:878-893`) |
| `finish_project` | `economy.rs:895` |
| `take_over_private_works` finishes a private project at once | `enterprise.rs:411-428`, called daily at `economy.rs:691` |
| Load check: `days_left ∈ 1..=days_on` | `persistence.rs:212-231` |

A province can hold one project. This encoding is sound. On conquest, the
project carries over to the new owner, and `localise_companies` re-points
`investor` each month. That is deliberate, and nothing becomes inconsistent.

`Country::public_project: Option<(ProvinceId, Build)>` (`model.rs:388`) is an
AI public project waiting for materials. It is re-checked against the owner
each time it is read (`economy.rs:1745-1748`). **Low risk.**
`Market::public_project` (`model.rs:543`) has no readers. It is a dead field
that is serialized as `null` in every save.

### 2.2 Ground layout facilities (app, `.layout.json` sidecar)

**States** (derived per facility):
- planned: `ready_day > day`;
- open: `ready_day <= day` and its terminal is active;
- closed: open by date, but its terminal ordinal is at or above the installed
  level (`Layout::closed`, `construction.rs:101-105`).

**Encoding:**
- `Facility { id, province, build, point, rotation, ready_day }`
  (`construction.rs:63-71`).
- A facility's plant-freight terminal is **not stored**. It is derived as "the
  number of facilities of the same build in this province with a lower id"
  (`Layout::terminal`, `:107-127`).
- The sim's `PlantFreight::active` treats `unit < installed level` as live
  (`plant_freight.rs:196-206`).

So the layout's id order must always agree with the sim's level numbering, and
only `ready_day` connects the layout to the sim's construction timer.

**Findings:**

- **P1. An upgrade during same-industry construction swaps the terminals.
  CONFIRMED by trace.**
  1. A province has a working factory A at level L (layout ordinals
     `0..L-1`).
  2. The player builds a second factory B of the same industry. The layout adds
     B with a new id and a future `ready_day`.
  3. While B is building, the player upgrades A. `UpgradePlant` is allowed
     during construction, by design (`economy.rs:475-481`).
  4. The sim installs a level at once, records an annex with `unit = L`
     anchored to A, and sets `industries = L+1`.
  5. The app's `add_line` pushes the new line with an even newer id
     (`construction.rs:529-546`).
  6. The layout ordinals are now B → L and the line → L+1. The sim has unit L
     as A's annex.
  7. `closed()` reports the new line as **Closed works** (L+1 is not below
     L+1). B, still under construction, maps to the live terminal L.
  8. When B finishes, the two buildings are bound to each other's terminals:
     stores, freight routes and per-line batches are shown and connected
     against the wrong building. Steps 6–8 follow from the code; I did not
     reproduce them in a running game.
  9. Nothing in the UI gates the Upgrade button
     (`facility_inspector.rs:401-411`, `:465-473`).

- **P2. A downgrade closes the newest building, not the one inspected.
  CONFIRMED.**
  - `Action::Downgrade(province, build)` sends `Command::Demolish` with no
    anchor (`runtime.rs:1619-1632`). The sim removes the highest unit.
  - When the player downgrades from building A's panel, the facility with the
    highest ordinal turns into "Closed works". That can be another building, or
    one of A's annex lines.
  - Layout facilities are never removed (`grep facilities.retain` finds none),
    so closed records pile up.

- **P3. Sim annexes are not cleared when a level is demolished. SUSPECTED.**
  - `plant_freight.annexes` maps `(annex unit → site)`. `Demolish` lowers
    `industries` but leaves the annex entry in place (`economy.rs:345-445`
    never mentions annexes).
  - If that unit number is later reused by a new separate building, through
    `Build` or `finish_project`, the sim may still treat it as an annex of the
    old site. `UpgradePlant` overwrites the entry (`:493-494`); `Build` does
    not.

- **P4. The layout's `ready_day` can disagree with the sim's construction.
  SUSPECTED.**
  - `take_over_private_works` finishes an investor's project the day it lands
    in the led country. That happens after a conquest, or with an older save.
  - `reconcile` adds the facility with
    `ready_day = day + days_left` (`construction.rs:939-958`). After the
    take-over finishes the project early, the inspector still shows
    "Under construction · N days", and the facility has no connection dot until
    `ready_day`.
  - `reconcile` counts the facility (`:913`, `ready_day <= day || construction.is_none()`),
    so it does not add a second one. The two states are simply not reconciled.

- **P5. Facilities in lost provinces stay in the layout. CONFIRMED,
  low risk.** If a lost province is retaken after an AI owner scrapped levels,
  the extra records become Closed works.

### 2.3 Maintenance and idle plants

`Province::neglected: PerGood<u8>` counts consecutive missed maintenance
rounds. For the player it saturates at `NEGLECT_ROUNDS` and posts a warning
instead of scrapping (`economy.rs:2925-2941`). `status: PerGood<Bottleneck>`
is an explicit enum, rewritten each day. **Low risk.**

---

## 3. Trade

| Machine | Encoding | Verdict |
| --- | --- | --- |
| Shipment, in transit → delivered | `Shipment { from_province, to_province: Option, state: bool, arrives }` (`model.rs:510-525`); delivered in `arrive` (`economy.rs:849-873`) | `state = true` with `to_province = None` is representable. `arrive` then puts the goods into the country's market stock, not a stockpile. This can only happen on fixture maps. **Low.** |
| Ownership change blocked while cargo moves | `assign_owner` refuses while any shipment touches the province (`geography.rs:439-445`) | This guard is what makes sieges necessary. Every path that creates shipments checks `besieged` (`economy.rs:557`, `:2158`, `:2228`, `:2236`, `:2270`, `lanes.rs:330`, `:464`, `plant_freight.rs:681`, `:753`, `:785`). **Sound**, apart from the stale input in W1. |
| Standing import order | `ImportOrder { remaining, stockpile }` (`model.rs:500-507`); filled daily and dropped once the province changes owner (`lanes.rs:789-816`) | Lapses lazily. `import_backlog` can count a dead order until the next fill, which is less than a day. **Low.** |
| State export | `state_exports: Vec<(CountryId, ProvinceId, Good)>` (`model.rs:646`); skipped when the stockpile is empty or the owner has changed (`economy.rs:2256-2270`) | The sale loop drops these lazily; it also skips while the province is besieged. **Low.** |
| Stockpile (reserve) vs market stock | Two arrays per warehouse, shipments marked `state` | Two arrays rather than a state machine. Conquest moves the reserve with the warehouse, which is intended. **Low.** |

Besieged status is **derived** every time it is read (`geopolitics.rs:603-615`).
That is the right pattern. W1 is the one stored input that can go stale.

---

## 4. App

### 4.1 `GameClock` and `PendingDays`

| Encoding | Where |
| --- | --- |
| `GameClock { paused, speed, accumulator: f64, in_flight: u32 }` | `runtime.rs:385-393` |
| `PendingDays { task, base: World, days }`, held in a system `Local` | `:1813-1817` |

**States:**
- idle;
- accumulating;
- in flight;
- result accepted (`world == base`);
- result discarded (the world changed), which re-credits the accumulator only
  when unpaused (`:1836-1849`).

This machine is small and well guarded: the full-`World` equality check is the
single guard. No frame-side system writes `game.sim.world` outside commands,
apart from one test (`ui.rs:5833`).

**Findings:**

- **C1. Every accepted click throws away the day in flight. SUSPECTED, not
  measured.**
  - At the front the clock runs at 0.5 day/s, so each job covers one day.
  - Each `ClickStrike` that succeeds changes the shown world, so a job still
    computing is discarded and run again.
  - Clicking faster than an Earth day takes to compute delays the day, by up to
    `MAX_CLICKS_PER_ROUND` (24) repeats.
  - The outcome stays deterministic. Only the pace suffers.
- **C2. Load and New Game do not reset `in_flight`. CONFIRMED, cosmetic.**
  Moving markers are drawn ahead of the new world until the old job finishes
  and is discarded.
- **C3. Determinism depends on a claim I did not verify.** A discarded job
  leaves `game.sim` as `snapshot()`, a simulation with cold caches. The code
  comments say any cold-cache world continues exactly as the original would.
  Nothing here contradicts that, but I did not check it.

### 4.2 Saves, backups and the layout sidecar

**States:**
- world file, plus its `previous` copy;
- layout sidecar, plus its `previous.json` copy;
- backup world plus backup layout;
- background writer: idle, or writing (`AtomicBool`).

| Encoding | Where |
| --- | --- |
| `AutoBackup { last, day, writing }` | `runtime.rs:668-672`, `:679-726` |
| `Layout::save` | `construction.rs:151-169` |
| `persistence::save_atomic` | `persistence.rs:676-689` |
| The sidecar is accepted only if its `world_checksum` matches the loaded world, or matches the old checkpoint's migration | `construction.rs:170-197`, `persistence.rs:693-718` |

**Findings:**

- **S1. New Game writes the backup without waiting for the backup thread.
  CONFIRMED by reading (narrow window).**
  - `NewGame` writes `backup.json` and its layout on the frame
    (`runtime.rs:1766-1770`) without checking `writing`. The exit path waits up
    to 3 s (`:701-707`).
  - `Layout::save` uses a **fixed** temp name, `<save>.layout.tmp`
    (`construction.rs:154`), unlike `atomic_write`'s nonce
    (`persistence.rs:654`).
  - Two writers can therefore interleave on one temp file. Or the thread can
    leave a world at day D beside a layout stamped D+k.
  - Either way the backup's layout is rejected on load and the ground layout is
    lost.
- **S2. The world and its layout are not saved together. CONFIRMED.**
  - The world is renamed into place first and the layout second, in all four
    save paths.
  - If the layout write fails, or the app is killed between the two writes, the
    sidecar is stamped with the previous world's checksum and is rejected.
  - The `previous.json` fallback does not help: it pairs with the world's
    *previous* file, not the current one.
  - `fs::copy` to `previous.json` (`construction.rs:166`) is not atomic either.
- **S3. The validator does not check province ids in army and war fields.
  CONFIRMED.**
  - Not checked: `Army::stationed`, `Army::capital`, `War::siege`,
    `War::cooldowns`, `War::last_stands`, and the country ids in `truces`
    (`persistence.rs:424-476`).
  - An out-of-range `capital` panics in `update_capitals` (`:2185`) instead of
    being rejected at load.
  - Only corrupt or hand-edited saves can reach this.

### 4.3 Intents and selection

| Encoding | Where |
| --- | --- |
| `Intents(Vec<Action>)`, drained in order each frame | `runtime.rs:551`, `:769` |
| `pending_lead: Local<Option<(u16, Instant, u64)>>`, a two-step choose → `LeadReady` flow | `runtime.rs:742-763`, `:1144-1194` |

Findings:
- Actions queued after a `Load` in the same frame run against the newly loaded
  world, and carry facility, province and battle ids from the old one. The
  validators reject bad ids, but a valid id can now name a different object.
  SUSPECTED, low; it needs a script or two inputs in one frame.
- `Navigation` (`navigation.rs:82-123`) keeps `battle: Option<u16>`,
  `expanded_war`, `good` and `weapon` through Load, and they are never
  cleared when a war ends. Every reader falls back safely, for example
  `play.rs:1791-1793` uses index 0 when the focused battle is gone. **Low.**
- `Game { detail: bool, ground_country, province_picked, selected_deposit }`
  (`runtime.rs:237-250`) encodes the scene as a bool. Load and New Game reset
  each field explicitly. **Low.**

---

## 5. Ranked risk table

Columns: **P** = a player can hit it, **S** = save or sidecar hazard,
**D** = determinism hazard.

| # | Finding | Status | P | S | D | Why it ranks here |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | P1/P2: layout ordinal ↔ terminal mismatch after an upgrade during construction, or a downgrade | CONFIRMED (trace) | ● | ● | | Ordinary build actions bind stores and freight to the wrong building. Persisted in the sidecar. |
| 2 | A1/A2: `capital`/`capital_fell` never reset outside war | CONFIRMED | ● | ● | | Lets the player open several battles at once. In the rare A2 path, an AI surrenders without losing its seat. Persisted in saves. |
| 3 | F1–F3: auto-fight expiry read three different ways | CONFIRMED | ● | | | Equipment wears out with no battle. The UI and the sim disagree on the last day. |
| 4 | S1/S2: world and layout not saved together; fixed temp name; New Game races the backup thread | CONFIRMED (reading) | ● | ● | | Loses the whole ground layout. Rare but unrecoverable. |
| 5 | W1: stale `War::siege` | CONFIRMED | ● | ● | | A province stops trading until the war ends. Persisted. |
| 6 | W2: `fight()` index skip after `retain` | CONFIRMED | ● | | ◐ | A war silently skips a day, possibly its supply tick. Deterministic, but a rule error. |
| 7 | L1/L2: Last Stand per war, never pruned | CONFIRMED | ● | | | Elimination with no Last Stand while a second war is open. AI keeps fighting the final battle after the country recovers. |
| 8 | P4: layout `ready_day` vs early take-over | SUSPECTED | ● | | | Shows a wrong "under construction" and hides the connection dot. |
| 9 | P3: sim annexes kept after demolish | SUSPECTED | ● | ● | | A new building may inherit an old annex mapping. |
| 10 | C1: clicks discard the day in flight | SUSPECTED | ● | | | Slows the war clock. Not measured. |
| 11 | S3: unchecked ids in army and war fields | CONFIRMED | | ● | | Corrupt saves panic instead of being rejected. |
| 12 | A3, 1.6: landless countries keep their army and wars | SUSPECTED | | | | Zombie upkeep. Money is conserved. |
| 13 | I1: invasion warning outlives a war the player started | CONFIRMED | ◐ | | | Wrong news line only. |
| 14 | Dead `Market::public_project`, expired truces, `state` shipment with no province | CONFIRMED | | ◐ | | Untidy rather than harmful. |
| 15 | C2, `Navigation` kept through Load | CONFIRMED | ◐ | | | Cosmetic. |

No finding breaks determinism: nothing depends on hash order, wall-clock time
or thread scheduling. W2 is ◐ only because the rules it applies depend on where
a war sits in `World::wars`.

---

## 6. Explicit types for the top five

The constraint for all five sketches: any new serialized field must use
`#[serde(default, skip_serializing_if = …)]`, so that a world with nothing in
it encodes to the same canonical JSON. Otherwise `World::checksum` changes and
`Layout::load` rejects the sidecar (`construction.rs:186-193`).

`compatible_layout_checksum` (`persistence.rs:693-718`) accepts a sidecar
whose checksum matches the old checkpoint, provided the old file *decodes
(including migration) to exactly the current world*. Every migration below
must therefore run inside `persistence::decode`, never later in the app.

### 6.1 Layout facility ↔ terminal (findings 1 and 9)

Store the terminal identity the sim assigned, instead of deriving it from id
order. The sim already knows it when `UpgradePlant` and `finish_project` run.

```rust
// statecraft_sim: report what was installed.
pub enum Installed {
    /// A new separate building: its own terminal.
    Building { unit: u16 },
    /// A line inside an existing building.
    Line { unit: u16, site: u16 },
}
// Command::Build and UpgradePlant return it (or the sim records it in
// PlantFreight, so the app reads it rather than guessing).

// statecraft (layout sidecar)
#[derive(Serialize, Deserialize)]
pub enum FacilityState {
    /// Waiting for the province's construction job; no terminal yet.
    Planned { ready_day: u64 },
    /// Live terminal. `unit` is the sim's level number, not an id-order ordinal.
    Open { unit: u16 },
    /// Its level was demolished or scrapped. Kept for the map; no terminal.
    Closed,
}
pub struct Facility { id, province, build, point, rotation,
    #[serde(flatten)] state: FacilityState }
```

- `Planned → Open` happens when the sim's `construction` for that province
  finishes, not on `ready_day`. That also removes P4.
- `Demolish` gains an `anchor`, as `UpgradePlant` has, and moves exactly that
  facility to `Closed`.
- The sim's `Demolish` drops or renumbers the matching `annexes` entry (P3).

**Migration cost: medium.**
- The sidecar is a separate file, and `Facility` does not use
  `deny_unknown_fields`.
- Old layouts are migrated on load by computing today's id-order ordinal once.
  That reproduces exactly what the game does now, broken cases included, and
  the sidecar format becomes version 2.
- Old binaries cannot read v2 sidecars, so a v2 sidecar is dropped if an old
  binary loads it. This is acceptable for a sidecar.
- The world save does not change, so the checksum is not affected.
- About 25 read sites in `construction.rs`, `facility_inspector.rs`,
  `factories_ui.rs` and `ground.rs` change from `ready_day <= day` and
  `terminal(f)` to a `match`.

### 6.2 Seat of government (finding 2)

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Seat {
    /// Never at war yet.
    #[default]
    Unset,
    Held(ProvinceId),
    /// Fell on `since`. Only meaningful while at war with the holder.
    Lost { seat: ProvinceId, since: u64 },
}
impl Army { pub fn seat_lost(&self) -> Option<u64> { … } }
```

- One `fn reseat(&mut World, CountryId)` runs at three points: each war day
  (as now), on peace (`Act::Peace`, before the war is removed), and on every
  `assign_owner` from `return_cut_off` and `surrender`.
- `reseat` turns `Lost` back into `Held(largest)` whenever no war with the
  holder remains.
- `launch_attack`, `surrender_day` and `DamageFactors` read only `seat_lost()`.
  A1 and A2 can then no longer happen.

**Migration cost: low to medium.**
- The cheapest option keeps the wire format: keep the two fields, make them
  private, add the three `reseat` calls, and expose `seat()`. There is no
  checksum change.
- The full enum serializes as `#[serde(default, skip_serializing_if = "Seat::is_unset")]`.
  Old `capital`/`capital_fell` are read through `#[serde(default)]` and
  converted in `decode`.
- Saves with a capital will then re-encode differently, and they keep their
  sidecar only through `compatible_layout_checksum`. That works, because the
  conversion runs in `decode`.
- The ruleset string should be bumped so that old binaries refuse new saves.

### 6.3 Fight order (finding 3)

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FightOrder {
    #[default]
    Manual,
    Auto { until: Until, permille: NonZeroU16 },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Until { Day(u64), Stopped }
impl FightOrder {
    /// The one test the sim and the UI both use.
    pub fn active(&self, day: u64) -> Option<NonZeroU16> { … }
}
```

- `war_logistics`, `side_strikes` and `auto_fight_row` all call `active(day)`.
- Expiry becomes a value, not a mutation that only `side_strikes` makes.
  Whether peace resets to `Manual` is a design decision; F3 asks for it to be
  made explicitly.

**Migration cost: low.**
- `Option<AutoFight>` maps one to one. Keep the field name and use a custom
  `Deserialize` that reads the old shape (`until == u64::MAX` becomes
  `Stopped`).
- Serialize with `skip_serializing_if = "FightOrder::is_manual"`.
- Old saves with an order re-encode differently. Convert in `decode`, as in
  6.2.
- A cheaper fix: keep the type and add `AutoFight::active(day)`. That needs no
  format change and covers F1 and F2 entirely.

### 6.4 Save set (finding 4)

```rust
/// One checkpoint: a world and its layout, written as a pair.
struct SaveSet<'a> { path: &'a Path, world: &'a World, layout: &'a Layout }
enum Writer { Idle, Busy(std::thread::JoinHandle<Result<(), String>>) }
```

- A single `Resource<Writer>` serializes every write to a path: manual Save,
  New Game, the backup thread and exit.
- A call that finds `Busy` joins it first.
- The layout uses `atomic_write` with a nonce temp, and is written **before**
  the world, so that a world file never sits beside a layout stamped for a
  later world.
- Alternatively, add `previous`-style fallback pairing by checksum: `Layout::load`
  already tries both files, so writing the layout first is enough.

**Migration cost: low.** No format change; about 60 lines in `runtime.rs` and
`construction.rs`.

### 6.5 Siege (finding 5)

Delete `War::siege` as stored state. `besieged()` already derives a siege from
`battles[*].attacker_ground >= GROUND_GOAL`, which is what `siege` caches. A
battle that leaves the list then stops besieging the province automatically.

```rust
#[serde(default, skip_serializing)]   // read old saves, never write
siege: Option<ProvinceId>,
```

`decode` sets the field to `None` after loading.

**Migration cost: low.**
- Only old saves taken mid-siege re-encode differently, and those keep their
  sidecar through `compatible_layout_checksum`.
- Behaviour change: a province whose won battle was called off resumes trade
  the next day. Before, it stayed blocked until the war ended.
- `battle_hud.rs` already derives its siege display from the battle, not from
  this field.

---

## Not done

- No finding was reproduced in a running game or a test.
- P1's terminal swap, C1's pacing and S1's race are the three most worth
  turning into regression tests:
  - P1: a provincial fixture; build, upgrade during construction, then finish.
  - C1: time `drive_simulation` with scripted clicks.
  - S1: run two `Layout::save` calls in parallel on one path.
- I did not audit `provincial_freight.rs`'s depot and cargo lifecycle, the
  `enterprise` company records, or `battle_feed.rs` and `battle_hud.rs` beyond
  the reads cited above.
