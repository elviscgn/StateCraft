# Playable provincial industrial chain

Implemented 5 November 2026 as an **opt-in experiment**, using the existing
campaign local-freight integration. The default Earth campaign remains national;
no existing campaign is migrated automatically. Rendering, ground geography,
settlements, camera controls and embedded assets use the existing native systems.

## Play

Build `./scripts/bundle-macos.sh --debug`, then run:

```sh
./dist/StateCraft.app/Contents/MacOS/statecraft \
  --provincial-slice --save-dir /tmp/statecraft-my-chain
```

The application opens paused on Ground with Economy → Logistics open. Its
prototype geography contains the existing three countries and six provinces;
Aster's two neighbouring provinces provide the tutorial chain. This is not the
Earth campaign. The directory must be explicit and separate from campaign saves.
F5 saves and F9 restores; restarting with the same directory continues the slice.

1. In Logistics, select Westhaven and build a tool works. Select Greenfold and
   build a steel works. Each uses six local steel, two local tools and treasury
   money paid to domestic contractors. The six starter steel in each province
   therefore cannot also become recipe inputs. Both projects take five days.
2. Advance five days. Greenfold's existing mine extracts finite ore; its steel
   works uses local ore, workers, electricity and funded wages. Westhaven's tool
   works reports missing steel. All daily outputs are staged before publication.
3. Send two tonnes of steel from Greenfold to Westhaven. Stock leaves immediately;
   destination space is reserved. Advance one day: steel remains inaccessible.
   Advance another: it arrives before production and supports one tool batch.
4. Disconnect the link. New dispatches fail and downstream production stops once
   on-hand steel is gone. Already dispatched contracts still arrive as scheduled.
5. Reconnect and expand the corridor. Expansion consumes two steel and one tool
   physically at Greenfold and transfers 300 treasury credits to contractors.
   It immediately adds two tonnes/day. Send two two-tonne loads on the same day;
   after two days they support two tool batches. Further loads share that capacity
   with all other goods and the reverse direction.

The scrollable inspector shows both local stocks and reserved incoming amounts,
warehouse capacity **per good**, installed works, daily batches, labour and energy
usage, recipe input requirements, actual bottleneck decisions, connection status,
shared daily usage and shipment departure/arrival dates. Panel selection and
province inspection do not reframe the camera. Existing ground placement also
calls the same paid construction validator. The inspector's build buttons commission
province-level capacity without assigning a freeform visual site.

## Inspect other countries without leading them

Select a foreign province on World and open Country, Provinces or Economy.
The panel subtitle names the selected country, while the top account bar continues
to show your nation. Production, accounts, trade, provincial stocks and shipments
follow the selection. The country summary offers inspection directly; "Lead this
nation" remains a separate optional action. Operating controls appear only for
your nation, and command ownership validation remains authoritative. Inspection
itself does not change the scene, camera, leadership or economic state.

For repeatable offline review captures, `--capture-screen NAME` chooses country,
budget, people, country-economy, provinces, economy, production, markets, trade,
companies, logistics, diplomacy, military, technology, skills or summary. Combine
it with `--capture FILE.png`, `--focus-country NAME`, optional `--world`, and
`--capture-size 1440x1800` for tall panels. `--focus-country` selects/framing for
capture; it does not lead that country. These are native rendered captures.

## Authority and limits

`World.local_freight` owns provincial stock, link usage and cargo. National stock
is moved rather than copied at activation, and remains zero. `World::total_goods`
includes warehouses and transit exactly once. Existing local production, household
consumption and construction all use this authority. Enterprise/household/treasury
accounts remain national aggregates with real counterparties; there is no provincial
sale or freight fee. Starter endowments, the ore deposit and power budgets are
explicit scenario inputs, not tick income. Power is a fixed local MWh/day budget;
there is no fuelled generator or physical electric grid in this slice.

Links are authored direct corridors between the neighbouring prototype provinces.
They are not geometry-derived road/rail graphs. Drawn route plans, decorative
roads, railways and harbours still confer no transport capability. Closing a link
retains its stable vector slot and contracts. Expansion is immediate and paid;
there is no timed corridor construction, vehicle fleet, automatic dispatch,
multihop routing, new-link construction, warehouse expansion or ownership change.
The inspector sends manual two-tonne orders; dispatch APIs accept other positive
amounts, always atomically bounded by stock, capacity and reservations.

Production retains the existing nationally shared working-buffer targets, even
though inputs and output storage are physically local. Stock at the wrong location
can therefore constrain replenishment through the working-buffer policy. The
inspector reports that separate cause. Households consume local food/tools, so
produced tools can be purchased on the same day and need not accumulate in storage.
Food scarcity after starter food runs out is real; build and supply local food
works through the existing five-good recipes for longer play.

International trade and AI investment are disabled for **all countries** in this
experimental world. National market panels explicitly say they are unavailable.
Country accounts, local household demand, wages, income transfers, construction
and saving remain active. This is not a fully integrated multinational campaign.
Next work should implement destination-aware international contracts/reservations,
local replenishment targets and funded standing freight orders before enabling
AI investment or migrating the default campaign. New authored or constructed
corridors should then translate geography/placement into validated graph changes.

Local saves now use `foundation-local-freight-4`; national saves remain
`foundation-1`. Local rulesets 1–3 can be read; 1–2 still reject construction.
Ruleset 3's valid in-progress construction is retained. Closed connections persist
and outstanding cargo resumes exactly. Older binaries reject the new ruleset.

## Verification

Automated coverage includes paid construction, upstream extraction/production,
downstream starvation, shared all-good/bidirectional capacity, two-day delivery,
closure with cargo outstanding, paid expansion/recovery, foreign/invalid commands,
insufficient local expansion materials and funds, goods/account reconciliation and
save/load continuation. Existing warehouse reservation and production resource
regressions remain in the workspace suite.

Native acceptance uses the real application, intent queue, daily simulation,
checkpoint files and renderer:

```sh
./dist/StateCraft.app/Contents/MacOS/statecraft \
  --provincial-slice --smoke --save-dir /tmp/statecraft-provincial-native \
  --capture /tmp/statecraft-provincial-native/chain.png
```

The script checks zero tool batches before delivery, one on first delivery, zero
after starvation, and two after expansion; it saves/loads with cargo in transit.
The PNG callback rejects blank captures before certifying completion. This is a
short native acceptance check, not sustained FPS, thermal or energy evidence.
