# Next development slices

Updated 5 November 2026. Current native presentation is described in
[world-rendering.md](../world-rendering.md); implemented features are not future tasks.

## Immediate native priorities

- Refine organic street layouts, shoreline edging, river mouths/confluences and
  terrain incision. Review several countries at near and far zoom after rebuilding.
- Broaden human interaction coverage for construction on slopes/coasts, route plans,
  panel navigation, scroll/trackpad feel and marginal-zoom label visibility.
- Measure developed campaigns with actual presented frames and sustained memory,
  thermal and energy tooling before making performance claims.

The animated ocean/rivers, population-based capital scenery, decorative harbours,
fixed foreign-country anchors, dismissible summary and app logo icon are implemented.
Ports and drawn roads still do not provide physical transport gameplay.

## Simulation and production priorities

Foreign country/economy inspection now follows the selected province independently
of leadership; operating controls remain ownership-gated.

The [opt-in native provincial chain](provincial-playable-slice.md) now supplies
local production, funded construction, manual delayed freight, corridor closure
and paid capacity expansion on the prototype map. This remains experimental.
The next logistics slice is local replenishment targets and funded standing orders,
then provincial destinations for international trade and AI compatibility before
migration of the default Earth campaign.


1. **Province logistics and production control.** Replace national instant pooling
   with provincial inventories, local freight links and shared edge capacities.
   Add a producer's enable/disable control and a supply-chain inspector that uses
   the actual decisions. Preserve in-transit reservation, batch fairness and
   conservation tests. This is the most important next slice: it connects resource
   geography, construction and shortages without adding an arbitrary GDP modifier.
2. **A small, versioned content registry.** Give goods, recipes, buildings and
   technologies stable content IDs; validate references and cycles. Expand to
   perhaps 12–20 goods with meaningful energy/construction chains before 104.
   Separate conserved quantities, fuels, emissions/waste and resource deposits.
   Keep a content/rules version in saves; do not silently reinterpret a campaign.
3. **Household and enterprise detail.** Add local population cohorts, employment,
   consumption budgets, wages, ownership and explicit operating accounts. Replace
   the present aggregate transfer/recapitalization rules deliberately. Define value
   added, depreciation, tax bases and national accounts before showing GDP. Build
   funded public services and education before income/technology bonuses.
4. **World and map depth.** More provinces, adjacency, terrain, resource discovery,
   ports and a seeded geography generator. Introduce stable IDs/tombstones and
   ownership transfers with tests that people, assets and obligations follow the
   intended rules. Stream detailed settlement visuals by visibility; measure map
   meshes and Retina fill cost separately from economic work. Refine the existing embedded Kenney
   model set while retaining licences and provenance.
5. **Smarter nations, then geopolitical mechanics.** Improve investment with
   expected delivered costs, profitability and risk. Add observable trade policy
   and route access, then diplomacy. Warfare should damage/control territory,
   infrastructure, workers and stockpiles, producing consequences through those
   causes. Introduce military production and budgets through the same content and
   account systems as civilian production.

Before each expansion, add a small reproducible scenario, inspect the native
result and benchmark a developed world. Keep simulation work bounded; introduce
parallel country planning only after serial timings identify a material limit.
Release builds, multi-hour memory/thermal profiling, an autosave schedule/recovery
UI, accessibility, scalable layout, graphics preferences, signed distribution and
save migrations are needed before calling this a production-ready game.
