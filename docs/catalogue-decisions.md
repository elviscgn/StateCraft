# Catalogue reconciliation — open design decisions

The supplied 119-item production atlas is the historical production reference.
The older market file actually contains 120 rows; its old IDs/names are not silently
substituted for production-atlas IDs. Original files remain unchanged in art/reference.

Applied owner decisions: remove Clay, Stone, Rice, Potatoes; fold Hydraulic systems
into Mechanical components; keep Furniture, Household appliances, Cooking oil and
Clothing. Retain the other draft entries as an art scope, not a frozen economy.

Arithmetic: 119 − 4 removals − 1 merge = 114. Reaching 104 still requires recovering
or deciding ten additional removals/merges. Artwork is reusable if those later change.
Milk and Cheese are held because dairy was still being reconsidered; 112 retained
entries are ready for artwork. No further cuts are inferred from Rust implementation.

Decisions still needed before content IDs or recipes are locked:

1. Milk: retain raw milk, replace it with a broader dairy commodity, or remove it?
   Cheese currently takes Milk; decide its fate together with that input.
2. Concrete takes Cement, Sand and removed Stone. Define the replacement input or
   abstraction rather than quietly deleting mass from a recipe.
3. Bricks take removed Clay and Coal. Decide whether clay becomes an untraded site
   input, whether the brick recipe changes, or whether bricks join the later cuts.
4. Agricultural machinery takes Hydraulic systems. Confirm the resulting bill of
   materials through Mechanical components; the art brief already reflects the
   confirmed conceptual merge without creating a new economic recipe.
5. Recover or decide the remaining cuts/merges to reach the intended 104 items.
   Keep advanced electronics, machinery, vehicles, military equipment and the
   industrial chains represented, as instructed by the owner.
6. Latest geological additions: decide which, if any, become distinct extracted,
   refined or traded goods. Deposit types alone do not establish manufacturing IDs.

The historical market file also uses names absent from the production draft:
Base chemicals, Electronic waste, Industrial gases, Mechanical parts, Pig iron,
Precision bearings, Preserved fish, Used batteries. The production atlas instead
contains Air defence systems, Crude iron, Electronic scrap, Industrial chemicals,
Jet engines, Mechanical components and Missiles. Treat these as historical
version differences, not evidence of the unexported final ten cuts.

Art status is machine-readable in `assets/art/coverage.json`. Excluded and held
entries are always visible; a placeholder is never counted as generated artwork.
