# Optional private margin calculator

Markets normally opens with prices and weekly price changes. “Show my margin
estimates” adds a small estimated margin beneath each item and a cost breakdown
for the selected item. “Hide margin estimates” restores the price-only view.
This is an optional tool for doing the maths, not an investment score or a list
of industries the game tells the player to build. It changes no simulation, AI
scoring, accounts, production, prices or save fields.

The estimate always uses the led nation, including when inspecting a foreign
country. It evaluates the selected province if owned, otherwise the first owned
province, and names that context. It does not silently adopt a foreign nation's
wages, tax or technology. The helper is in `statecraft::market_ui`, not an AI
decision path or information given to another nation.

The per-batch estimate is output at current quotes, less recipe inputs at current
quotes, the existing national wage/productivity calculation and the sales tax
that would apply if the batch sold. The percentage divides that remainder by
gross sales: it is a margin on sales, not markup, return on capital, a GDP bonus
or a forecast of daily profit. Import tariffs, maintenance, power supply costs
and construction costs are excluded and labelled. Inputs are valued at current
quotes even when already owned. Actual prices and costs can change during the
displayed construction period, and actual sales require buyers and logistics.

The selected item's detail names an existing requirement where relevant: the
normal build validator's skill/resource/site requirement, spare power, spare
workers or a missing batch of inputs. It does not predict buyers, recommend an
industry, assign stars or choose a strategy. A profitable quoted batch can still
be a bad investment; discovering demand, timing and a reliable supply chain
remains the player's job. There is no arbitrary "good margin" threshold.

Focused tests check sensitivity to wages, input costs and sales tax, profitable
but skill-locked factories, foreign-inspection context and equality of the World
before/after inspecting every item. The margin toggle is session-only; normal
Markets starts with it off. It does not require restarting the campaign, but the
native app must be relaunched to load its new executable. Save current play first.

For isolated visual review, `--capture-screen opportunities` opens Markets with
the calculator visible; ordinary `--capture-screen markets` captures its default
price-only state. Both use the regular native UI and read-only estimates.

Validation on 7 November 2026: focused native tests passed (64 passed, one
existing ignored test); the background workspace run passed (213 passed, four
existing ignored tests). Formatting and Clippy with warnings denied passed.
The debug bundle was rebuilt and signed, and both default and calculator-enabled
Markets captures were visually inspected using an isolated campaign. The running
player session was not closed or overwritten; relaunch remains the player's
choice after saving.
