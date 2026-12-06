# Stage 0: the assistant's success rate and cost

Generated 2026-12-06 15:24 · prices of 2026-12-05 · 40 runs · estimated spend US$ 1.75 of US$ 5.00

## By configuration

| Configuration | Success | p50 cost | p90 cost | Steps p50/p90 | Cache read (mean) | Cache written (mean) | Input from cache | End | Spent |
|---|---|---|---|---|---|---|---|---|---|
| haiku 5.5 · medium · all (provisional) | 16/20 (80%) | US$ 0.0120 | US$ 0.2635 | 11/30 | 1068242 | 45113 | 96% | done 17, step_limit 3 | US$ 1.37 |
| haiku 5.5 · medium · all · clear (provisional) | 18/20 (90%) | US$ 0.0067 | US$ 0.0171 | 8/17 | 612178 | 18840 | 97% | done 19, step_limit 1 | US$ 0.38 |

## Gate to stage 1

Success ≥ 80% and p90 cost < US$ 1.00 per task, with every task in every repetition.

No configuration passed.

## By task

Passes/runs · p50 cost.

| Task | haiku 5.5 · medium · all | haiku 5.5 · medium · all · clear |
|---|---|---|
| bathroom | 4/5 · 0.007 | 5/5 · 0.007 |
| ergonomics-review | 2/5 · 0.264 | 4/5 · 0.005 |
| fitted-wardrobe | 5/5 · 0.005 | 5/5 · 0.005 |
| kitchen-cut-list | 5/5 · 0.016 | 4/5 · 0.013 |

## Most common failures

- **bathroom**
  - 1× basin: 0 (needs 1)
- **ergonomics-review**
  - 1× score 0 (it was 24)
  - 1× score 14 (it was 24)
- **kitchen-cut-list**
  - 1× did not call cut_list
  - 1× the final summary does not deliver the cut list
