# Stage 0: the assistant's success rate and cost

Generated 2026-12-06 16:10 · prices of 2026-12-05 · 225 runs · estimated spend US$ 2.47 of US$ 6.00

## By configuration

| Configuration | Success | p50 cost | p90 cost | Steps p50/p90 | Cache read (mean) | Cache written (mean) | Input from cache | End | Spent |
|---|---|---|---|---|---|---|---|---|---|
| haiku 5.5 · medium · all · 2026-12-06.2 · clear | 70/75 (93%) | US$ 0.0056 | US$ 0.0121 | 6/12 | 364922 | 11271 | 97% | done 74, step_limit 1 | US$ 0.64 |
| haiku 5.5 · medium · all · 2026-12-06.3 · clear | 67/75 (89%) | US$ 0.0052 | US$ 0.0142 | 7/14 | 393137 | 15439 | 96% | done 73, step_limit 2 | US$ 1.04 |
| haiku 5.5 · medium · all · 2026-12-06.4 · clear | 65/75 (87%) | US$ 0.0055 | US$ 0.0127 | 6/13 | 352060 | 13366 | 96% | done 74, step_limit 1 | US$ 0.79 |

## Gate to stage 1

Success ≥ 80% and p90 cost < US$ 1.00 per task, with every task in every repetition.

- haiku 5.5 · medium · all · 2026-12-06.3 · clear
- haiku 5.5 · medium · all · 2026-12-06.4 · clear
- haiku 5.5 · medium · all · 2026-12-06.2 · clear

The cheapest that passes (the default candidate, A7): **haiku 5.5 · medium · all · 2026-12-06.3 · clear**.

## By task

Passes/runs · p50 cost.

| Task | haiku 5.5 · medium · all · 2026-12-06.2 · clear | haiku 5.5 · medium · all · 2026-12-06.3 · clear | haiku 5.5 · medium · all · 2026-12-06.4 · clear |
|---|---|---|---|
| bathroom | 5/5 · 0.006 | 5/5 · 0.009 | 4/5 · 0.008 |
| bed-blocking-door | 5/5 · 0.004 | 5/5 · 0.004 | 5/5 · 0.007 |
| brighter-living-room | 5/5 · 0.003 | 5/5 · 0.002 | 5/5 · 0.003 |
| dining-for-six | 5/5 · 0.004 | 5/5 · 0.003 | 5/5 · 0.004 |
| double-bedroom | 5/5 · 0.006 | 5/5 · 0.006 | 5/5 · 0.005 |
| ergonomics-review | 3/5 · 0.012 | 1/5 · 0.087 | 4/5 · 0.025 |
| fitted-wardrobe | 5/5 · 0.004 | 5/5 · 0.005 | 5/5 · 0.004 |
| floors | 5/5 · 0.002 | 5/5 · 0.002 | 5/5 · 0.002 |
| home-office | 5/5 · 0.006 | 5/5 · 0.005 | 5/5 · 0.004 |
| kitchen-cut-list | 3/5 · 0.014 | 4/5 · 0.016 | 0/5 · 0.013 |
| laundry | 5/5 · 0.009 | 5/5 · 0.007 | 5/5 · 0.006 |
| lighting-to-standard | 5/5 · 0.003 | 5/5 · 0.003 | 5/5 · 0.003 |
| living-room | 5/5 · 0.006 | 5/5 · 0.005 | 5/5 · 0.006 |
| single-storey-house | 5/5 · 0.011 | 4/5 · 0.012 | 4/5 · 0.011 |
| two-bedroom-apartment | 4/5 · 0.010 | 3/5 · 0.011 | 3/5 · 0.011 |

## Most common failures

- **bathroom**
  - 1× basin: 0 (needs 1)
- **ergonomics-review**
  - 2× error and warning findings: 42 (there were 42)
  - 2× score 24 (it was 24)
  - 1× score 0 (it was 24)
- **kitchen-cut-list**
  - 8× the final summary does not deliver the cut list
  - 6× did not call cut_list
  - 1× layout errors: opens_into: {"against":{"bounds":[[-7.5,-7.5],[7.5,257.
- **single-storey-house**
  - 2× doors: 0 (needs 5)
  - 2× windows: 0 (needs 4)
- **two-bedroom-apartment**
  - 3× doors: 0 (needs 5)
  - 3× windows: 0 (needs 3)
  - 2× doors: 4 (needs 5)
