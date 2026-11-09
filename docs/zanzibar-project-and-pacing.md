> Updated progression, new-factory connections, route timing and navigation: see
> [8 November changes](industrial-progression-2026-11-08.md). Historical details below
> describe the earlier implementation.

# Zanzibar's first industrial project and construction pacing

Implemented 7 November 2026. This is a first balance pass, not a claim that a
campaign's pacing has been settled by automated checks.

## A project inside the existing campaign

Zanzibar's Ground now shows a dismissible project card. Economy → Today always
contains the detailed project and can restore the card. It follows the existing
farm → flour mill → bakery recipes, building any missing farm and mill, with a port for paid supplies and export
sales. It does not replace the campaign, restrict the catalogue, reset an existing
economy, award starter money or add a second production simulation.

The current starting island has a bakery and finite stocks, but no installed wheat
farm. The project reads those actual capacities and includes the farm as a paid
step; it does not rely on older notes that described a starter farm.

The detail shows five checkpoints, the next actual constraint, daily production,
local market stocks, household bread purchases, export quantities and incoming
contracts with their destination and arrival date. Production achievements use
existing reports, monthly history and once-only experience records; imported
stock does not count as local production. The transient completion messages do
not award experience and do not alter checkpoints or saves.

The next action opens normal ground placement, orders missing construction
materials into the state stockpile, orders plant inputs into market stock, or
opens the relevant production, budget or trade view. Placement still requires
explicit confirmation and the normal paid construction validator. Orders use the
existing purchase command: they can partially fill or fail if another order used
the cash, surplus or lane capacity. Incoming materials count toward outstanding
needs, preventing repeated clicks from duplicating the same planned order.

After the first chain works, unmet bread purchases suggest expanding its smallest
installed recipe throughput. A power, input, workforce, cash or storage constraint
is considered before that suggestion. Once exports are recorded, a low-skill
country without a school is offered education as its next project; funded
teachers and the normal skills threshold still determine its result.

This guide is deliberately specific to the led Zanzibar Earth campaign. Foreign
inspection cannot direct its actions into somebody else's province. Ground roads
and rail drawings remain plans; this change does not claim geometry-derived
freight or a physical electrical network. The original five-good prototype and
provincial experiment remain available.

## New construction durations

The previous five-day timer made a car plant as quick to install as a farm. New
Earth projects now use one shared `Build::days_on` function, including private and
AI construction, catalogue quotes, placement, completion and saved layout dates.

| Project | Economic days |
| --- | ---: |
| Basic industry, including farms, mills and bakeries | 15 |
| Road access | 20 |
| Port | 45 |
| School, solar and wind generation | 60 |
| Coal and gas generation | 90 |
| Industrial industry or industrial park | 120 |
| University | 180 |
| Advanced industry, including car plants | 540 |
| Frontier industry | 900 |

These are gameplay durations, not historical engineering estimates. A game year
is 360 days. At normal speed the scheduler advances two days per second, so a
car plant takes about 4.5 minutes of focused simulation at 1×, or 22.5 seconds
at 12× before scheduling delays. Speed controls remain player-controlled; there
is no minimum real-time wait. A province still has one construction slot:
prepare local power and supply before committing to a major plant. Imports,
budgets, trade and projects in other provinces can continue during the wait.

The public command's existing upfront payment and material consumption remain.
There are no progress payments, construction crews or factory commissioning ramp
in this pass. Capacity is installed when the timer finishes; production still
requires actual inputs, power, workers, wage cash and demand. Existing completed
plants are not reduced and running jobs keep their saved remaining days.

The timer is widened to an integer `u16`; load validation bounds it by the
project's duration. New provincial Earth saves use `earth-provincial-3`, accepting
previous Earth rulesets without changing their remaining timers. Old binaries
reject the new ruleset. The prototype retains its five-day construction period.

## GDP presentation

GDP itself is still measured from value added. Early yearly levels are explicitly
labelled as annualised estimates from the available months. The growth percentage
now requires fifteen months: the latest three months compared with the same three
one year earlier. It no longer extrapolates a short startup jump into an annual
growth headline. This changes reporting, not output, prices or any actor's income.

## Readable trade figures

Trade now defaults to the last thirty recorded days, showing daily average export
and import receipts, actual period totals and retained item quantities. A sale on
Monday no longer disappears from the list on Tuesday. Latest-day numbers are
separately labelled below. Item quantities are not multiplied by a later price
and presented as historic revenue. The country overview, Today trade balance,
top-bar tax/transfer average and project bread totals use the same observations.

“Hold figures to read” keeps a dated financial snapshot on the Trade panel while
the simulation and live cargo continue. “Resume live figures” returns to the
current period. Held figures belong to the inspected country, are session-only
and clear on load; they cannot affect orders or authority.

`reporting.rs` keeps at most thirty days of country receipts and goods flows in
the saved World. Reports are captured after settlement, and a between-day paid
order is retained before the next report reset. Reading the current report also
makes a paused purchase immediately visible, once. Older saves start with the
actual report they contain and explicitly show the shorter recorded period; no
missing days are estimated or filled with invented receipts. Values in these
records never enter production, pricing, household budgets, GDP or AI decisions.

This adds bounded reporting data to checkpoints and daily copying of the selected
report fields. It is not a complete transaction ledger or a long-session memory
benchmark. Tests cover a one-off sale remaining through quiet days, expiration at
the thirty-day boundary, paid paused orders, saved continuation and holding the
display without pausing or changing the simulation.

## Validation and limits

Project tests execute the normal Zanzibar campaign using paid construction and
imports, reach local production, household purchases and export sales, and check
goods and money reconciliation. Observing the guide is tested against an
unobserved control and through exact saved continuation. Construction tests cover
long timers, payment once, no installed capacity before completion, old remaining
timers and invalid duration rejection. Native build and inspection results are
recorded in the final change report.

These checks do not establish long-session balance or whether late-game growth is
too strong. In particular, the new global investment delay may affect the timing
of shortages and AI growth. Human play should assess whether the period between
useful decisions feels satisfying at each speed before further price, output or
population balancing.

### Final checks on 7 November

- `cargo fmt --all --check`: passed.
- `cargo test --workspace --locked`: 211 passed, zero failed, four existing
  optional/long benchmark tests ignored. Summed test execution was 620.8 seconds
  in this run; other work and a playable app were active, and remaining tests
  were moved to lower CPU priority. This is one run, not a performance average.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: passed.
- `./scripts/bundle-macos.sh --debug`: built and signed the native app. Inspected
  the native Ground card and rendered project and Trade panels. The retained
  trade example used only normal paid commands, reached day 99, and showed zero
  exports that day alongside 20,898 Crowns of actual prior receipts across the
  last thirty days. Its goods and money reconciled before capture.
- The ordinary isolated native command smoke passed earlier in the change. A
  later capture smoke timed out while waiting for sustained window focus; it
  remained at stage zero and is not counted as passing. It was not restarted
  during play, avoiding competing interactive windows. Final native panel
  captures and headless intent/save/continuation checks passed.

The normal app was opened for play before the long final checks completed.
`AGENTS.md` now records that workflow: make the bundle playable after focused
checks, keep long checks in the background at lower priority, isolate test saves
and avoid smoke windows during play. The user's campaign was not overwritten by
these checks.
