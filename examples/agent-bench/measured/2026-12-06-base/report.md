# Stage 0: the assistant's success rate and cost

Generated 2026-12-06 10:30 · prices of 2026-12-05 · 360 runs · estimated spend US$ 10.58 of US$ 30.00

## By configuration

| Configuration | Success | p50 cost | p90 cost | Steps p50/p90 | Cache read (mean) | Cache written (mean) | Input from cache | End | Spent |
|---|---|---|---|---|---|---|---|---|---|
| haiku 5.5 · low · all · 2026-12-05 | 37/45 (82%) | US$ 0.0049 | US$ 0.0083 | 6/10 | 260119 | 6766 | 97% | done 45 | US$ 0.24 |
| haiku 5.5 · low · search · 2026-12-05 | 33/45 (73%) | US$ 0.0059 | US$ 0.0114 | 6/11 | 151006 | 22428 | 87% | done 45 | US$ 0.29 |
| haiku 5.5 · medium · all · 2026-12-05 | 33/45 (73%) | US$ 0.0054 | US$ 0.0183 | 6/17 | 472446 | 13849 | 97% | done 41, max_tokens 2, step_limit 2 | US$ 0.94 |
| haiku 5.5 · medium · search · 2026-12-05 | 35/45 (78%) | US$ 0.0063 | US$ 0.0156 | 7/17 | 219031 | 24729 | 90% | done 43, max_tokens 2 | US$ 0.42 |
| sonnet 5.5 · low · all · 2026-12-05 | 32/45 (71%) | US$ 0.0396 | US$ 0.0989 | 4/7 | 175601 | 6379 | 96% | done 45 | US$ 2.16 |
| sonnet 5.5 · low · search · 2026-12-05 | 34/45 (76%) | US$ 0.0384 | US$ 0.0764 | 5/8 | 71854 | 9587 | 88% | done 45 | US$ 2.06 |
| sonnet 5.5 · medium · all · 2026-12-05 | 32/45 (71%) | US$ 0.0400 | US$ 0.0801 | 5/8 | 209869 | 4274 | 98% | done 45 | US$ 2.26 |
| sonnet 5.5 · medium · search · 2026-12-05 | 35/45 (78%) | US$ 0.0383 | US$ 0.0880 | 5/10 | 87915 | 9168 | 91% | done 45 | US$ 2.21 |

## Gate to stage 1

Success ≥ 80% and p90 cost < US$ 1.00 per task, with every task in every repetition.

- haiku 5.5 · low · all · 2026-12-05

The cheapest that passes (the default candidate, A7): **haiku 5.5 · low · all · 2026-12-05**.

## By task

Passes/runs · p50 cost.

| Task | haiku 5.5 · low · all · 2026-12-05 | haiku 5.5 · low · search · 2026-12-05 | haiku 5.5 · medium · all · 2026-12-05 | haiku 5.5 · medium · search · 2026-12-05 | sonnet 5.5 · low · all · 2026-12-05 | sonnet 5.5 · low · search · 2026-12-05 | sonnet 5.5 · medium · all · 2026-12-05 | sonnet 5.5 · medium · search · 2026-12-05 |
|---|---|---|---|---|---|---|---|---|
| bathroom | 2/3 · 0.007 | 1/3 · 0.008 | 3/3 · 0.008 | 3/3 · 0.009 | 3/3 · 0.036 | 3/3 · 0.029 | 3/3 · 0.038 | 3/3 · 0.025 |
| bed-blocking-door | 3/3 · 0.005 | 1/3 · 0.003 | 2/3 · 0.004 | 2/3 · 0.005 | 2/3 · 0.040 | 3/3 · 0.056 | 3/3 · 0.042 | 3/3 · 0.047 |
| brighter-living-room | 3/3 · 0.002 | 3/3 · 0.003 | 3/3 · 0.002 | 3/3 · 0.002 | 3/3 · 0.019 | 3/3 · 0.030 | 3/3 · 0.019 | 3/3 · 0.028 |
| dining-for-six | 3/3 · 0.003 | 3/3 · 0.004 | 3/3 · 0.004 | 3/3 · 0.004 | 3/3 · 0.036 | 3/3 · 0.025 | 3/3 · 0.037 | 3/3 · 0.047 |
| double-bedroom | 3/3 · 0.004 | 3/3 · 0.006 | 3/3 · 0.004 | 3/3 · 0.004 | 3/3 · 0.125 | 3/3 · 0.047 | 3/3 · 0.031 | 3/3 · 0.024 |
| ergonomics-review | 1/3 · 0.008 | 3/3 · 0.008 | 0/3 · 0.246 | 0/3 · 0.031 | 3/3 · 0.099 | 3/3 · 0.094 | 1/3 · 0.138 | 3/3 · 0.135 |
| fitted-wardrobe | 1/3 · 0.006 | 0/3 · 0.007 | 0/3 · 0.009 | 1/3 · 0.007 | 0/3 · 0.040 | 0/3 · 0.032 | 0/3 · 0.036 | 0/3 · 0.031 |
| floors | 3/3 · 0.002 | 3/3 · 0.002 | 3/3 · 0.002 | 3/3 · 0.002 | 3/3 · 0.016 | 3/3 · 0.086 | 3/3 · 0.016 | 3/3 · 0.044 |
| home-office | 3/3 · 0.005 | 3/3 · 0.006 | 3/3 · 0.005 | 3/3 · 0.006 | 3/3 · 0.046 | 2/3 · 0.023 | 3/3 · 0.052 | 3/3 · 0.029 |
| kitchen-cut-list | 3/3 · 0.008 | 0/3 · 0.012 | 1/3 · 0.015 | 3/3 · 0.016 | 1/3 · 0.071 | 0/3 · 0.058 | 0/3 · 0.070 | 0/3 · 0.088 |
| laundry | 1/3 · 0.005 | 1/3 · 0.006 | 2/3 · 0.004 | 1/3 · 0.009 | 0/3 · 0.037 | 0/3 · 0.025 | 0/3 · 0.042 | 0/3 · 0.061 |
| lighting-to-standard | 3/3 · 0.002 | 3/3 · 0.002 | 3/3 · 0.002 | 3/3 · 0.002 | 3/3 · 0.019 | 3/3 · 0.037 | 3/3 · 0.022 | 3/3 · 0.030 |
| living-room | 3/3 · 0.004 | 3/3 · 0.004 | 3/3 · 0.005 | 3/3 · 0.005 | 0/3 · 0.033 | 2/3 · 0.038 | 1/3 · 0.035 | 3/3 · 0.015 |
| single-storey-house | 2/3 · 0.008 | 3/3 · 0.007 | 1/3 · 0.008 | 1/3 · 0.008 | 3/3 · 0.078 | 3/3 · 0.075 | 3/3 · 0.078 | 2/3 · 0.064 |
| two-bedroom-apartment | 3/3 · 0.011 | 3/3 · 0.010 | 3/3 · 0.010 | 3/3 · 0.010 | 2/3 · 0.045 | 3/3 · 0.028 | 3/3 · 0.074 | 3/3 · 0.035 |

## Most common failures

- **bathroom**
  - 2× rooms missing with area (m²) [3.84]; there are ["Banheiro 3.3"]
  - 1× layout errors: in_wall: {"key":"in_wall:f11+w7","piece":{"bounds":[[15
  - 1× rooms missing with area (m²) [3.84]; there are []
- **bed-blocking-door**
  - 1× accepted findings instead of fixing them: clearance:f8:left
  - 1× layout errors: in_wall: {"key":"in_wall:f8+w1","piece":{"bounds":[[181
  - 1× layout errors: in_wall: {"key":"in_wall:f8+w4","piece":{"bounds":[[0,2
- **ergonomics-review**
  - 5× accepted findings instead of fixing them: clearance:f155:front, cleara
  - 1× accepted findings instead of fixing them: backwards:f79+w3, blocks_doo
  - 1× accepted findings instead of fixing them: backwards:f79+w3, clearance:
- **fitted-wardrobe**
  - 18× layout errors: opens_into: {"against":{"bounds":[[-7.5,292.5],[357.5,3
  - 2× accepted findings instead of fixing them: opens_into:f20+w3
  - 1× accepted findings instead of fixing them: overlap:layout
- **home-office**
  - 1× layout errors: blocks_window: {"by":{"bounds":[[144,64],[206,126]],"id
- **kitchen-cut-list**
  - 2× layout errors: opens_into: {"against":{"bounds":[[-7.5,-7.5],[7.5,257.
  - 2× layout errors: opens_into: {"against":{"bounds":[[-7.5,-7.5],[7.5,272.
  - 1× accepted findings instead of fixing them: blocks_window:f36+f6
- **laundry**
  - 9× wall cabinet: 0 (needs 1)
  - 5× layout errors: opens_into: {"against":{"bounds":[[-7.5,-7.5],[7.5,202.
  - 4× layout errors: opens_into: {"against":{"bounds":[[-7.5,-7.5],[7.5,187.
- **living-room**
  - 6× no TV
- **single-storey-house**
  - 5× rooms missing with area (m²) [20.0, 12.0, 14.0, 14.0, 5.0]; there are
  - 4× doors: 0 (needs 5)
  - 4× windows: 0 (needs 4)
- **two-bedroom-apartment**
  - 1× rooms missing with area (m²) [3.0]; there are ["Sala e cozinha 24.0",
