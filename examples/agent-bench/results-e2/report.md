# Stage 0: the assistant's success rate and cost

Generated 2026-12-06 10:24 · prices of 2026-12-05 · 825 runs · estimated spend US$ 49.21 of US$ 55.00

## By configuration

| Configuration | Success | p50 cost | p90 cost | Steps p50/p90 | Cache read (mean) | Cache written (mean) | Input from cache | End | Spent |
|---|---|---|---|---|---|---|---|---|---|
| haiku 5.5 · low · all · baseline (provisional) | 36/45 (80%) | US$ 0.0050 | US$ 0.0099 | 6/11 | 279172 | 7084 | 98% | done 45 | US$ 0.25 |
| haiku 5.5 · low · all | 136/150 (91%) | US$ 0.0046 | US$ 0.0149 | 6/13 | 364033 | 11937 | 97% | done 148, step_limit 2 | US$ 1.51 |
| haiku 5.5 · low · search (provisional) | 41/45 (91%) | US$ 0.0065 | US$ 0.0130 | 7/15 | 214737 | 22956 | 90% | done 45 | US$ 0.34 |
| haiku 5.5 · medium · all | 143/150 (95%) | US$ 0.0066 | US$ 0.0185 | 7/17 | 483130 | 15653 | 97% | done 146, step_limit 4 | US$ 2.62 |
| opus 5.5 · low · all | 149/150 (99%) | US$ 0.0882 | US$ 0.2732 | 5/12 | 278496 | 7049 | 98% | done 150 | US$ 20.55 |
| opus 5.5 · medium · all (provisional) | 45/45 (100%) | US$ 0.1475 | US$ 0.4086 | 8/17 | 447034 | 10308 | 98% | done 45 | US$ 10.46 |
| sonnet 5.5 · low · all · baseline (provisional) | 31/45 (69%) | US$ 0.0369 | US$ 0.0647 | 4/6 | 178736 | 3263 | 98% | done 45 | US$ 1.80 |
| sonnet 5.5 · low · all (provisional) | 40/45 (89%) | US$ 0.0397 | US$ 0.0755 | 4/9 | 217878 | 4152 | 98% | done 45 | US$ 2.16 |
| sonnet 5.5 · medium · all | 135/150 (90%) | US$ 0.0409 | US$ 0.1255 | 4/11 | 248445 | 6058 | 98% | done 150 | US$ 9.51 |

## Gate to stage 1

Success ≥ 80% and p90 cost < US$ 1.00 per task, with every task in every repetition.

- haiku 5.5 · low · all
- haiku 5.5 · medium · all
- sonnet 5.5 · medium · all
- opus 5.5 · low · all

The cheapest that passes (the default candidate, A7): **haiku 5.5 · low · all**.

## By task

Passes/runs · p50 cost.

| Task | haiku 5.5 · low · all · baseline | haiku 5.5 · low · all | haiku 5.5 · low · search | haiku 5.5 · medium · all | opus 5.5 · low · all | opus 5.5 · medium · all | sonnet 5.5 · low · all · baseline | sonnet 5.5 · low · all | sonnet 5.5 · medium · all |
|---|---|---|---|---|---|---|---|---|---|
| bathroom | 3/3 · 0.004 | 10/10 · 0.007 | 3/3 · 0.009 | 10/10 · 0.007 | 10/10 · 0.086 | 3/3 · 0.195 | 3/3 · 0.040 | 3/3 · 0.035 | 10/10 · 0.037 |
| bed-blocking-door | 2/3 · 0.005 | 10/10 · 0.004 | 3/3 · 0.003 | 10/10 · 0.006 | 10/10 · 0.064 | 3/3 · 0.090 | 3/3 · 0.049 | 3/3 · 0.040 | 10/10 · 0.030 |
| brighter-living-room | 3/3 · 0.002 | 10/10 · 0.002 | 3/3 · 0.002 | 10/10 · 0.003 | 10/10 · 0.060 | 3/3 · 0.166 | 3/3 · 0.018 | 3/3 · 0.018 | 10/10 · 0.020 |
| dining-for-six | 3/3 · 0.003 | 10/10 · 0.003 | 3/3 · 0.004 | 10/10 · 0.004 | 10/10 · 0.076 | 3/3 · 0.126 | 3/3 · 0.035 | 3/3 · 0.035 | 10/10 · 0.036 |
| double-bedroom | 3/3 · 0.004 | 10/10 · 0.004 | 3/3 · 0.005 | 10/10 · 0.005 | 10/10 · 0.092 | 3/3 · 0.108 | 3/3 · 0.038 | 3/3 · 0.032 | 10/10 · 0.033 |
| ergonomics-review | 3/3 · 0.012 | 7/10 · 0.022 | 3/3 · 0.025 | 6/10 · 0.123 | 10/10 · 0.494 | 3/3 · 0.877 | 3/3 · 0.072 | 3/3 · 0.115 | 10/10 · 0.218 |
| fitted-wardrobe | 0/3 · 0.005 | 8/10 · 0.009 | 2/3 · 0.010 | 10/10 · 0.011 | 10/10 · 0.192 | 3/3 · 0.301 | 0/3 · 0.029 | 1/3 · 0.048 | 8/10 · 0.060 |
| floors | 3/3 · 0.002 | 10/10 · 0.002 | 3/3 · 0.001 | 10/10 · 0.002 | 10/10 · 0.030 | 3/3 · 0.041 | 3/3 · 0.016 | 3/3 · 0.016 | 10/10 · 0.015 |
| home-office | 3/3 · 0.005 | 10/10 · 0.004 | 3/3 · 0.006 | 10/10 · 0.005 | 10/10 · 0.076 | 3/3 · 0.147 | 3/3 · 0.040 | 3/3 · 0.038 | 9/10 · 0.042 |
| kitchen-cut-list | 2/3 · 0.009 | 8/10 · 0.013 | 3/3 · 0.009 | 9/10 · 0.014 | 10/10 · 0.210 | 3/3 · 0.356 | 0/3 · 0.058 | 2/3 · 0.074 | 8/10 · 0.099 |
| laundry | 1/3 · 0.007 | 10/10 · 0.006 | 3/3 · 0.009 | 10/10 · 0.008 | 10/10 · 0.102 | 3/3 · 0.154 | 0/3 · 0.044 | 3/3 · 0.051 | 9/10 · 0.068 |
| lighting-to-standard | 3/3 · 0.002 | 10/10 · 0.002 | 3/3 · 0.002 | 10/10 · 0.002 | 10/10 · 0.044 | 3/3 · 0.052 | 3/3 · 0.018 | 3/3 · 0.019 | 10/10 · 0.021 |
| living-room | 3/3 · 0.003 | 8/10 · 0.003 | 2/3 · 0.005 | 10/10 · 0.004 | 10/10 · 0.080 | 3/3 · 0.116 | 0/3 · 0.034 | 1/3 · 0.033 | 2/10 · 0.032 |
| single-storey-house | 3/3 · 0.007 | 7/10 · 0.010 | 2/3 · 0.011 | 8/10 · 0.012 | 10/10 · 0.121 | 3/3 · 0.166 | 1/3 · 0.065 | 3/3 · 0.059 | 9/10 · 0.069 |
| two-bedroom-apartment | 1/3 · 0.006 | 8/10 · 0.008 | 2/3 · 0.009 | 10/10 · 0.011 | 9/10 · 0.096 | 3/3 · 0.382 | 3/3 · 0.050 | 3/3 · 0.046 | 10/10 · 0.051 |

## Most common failures

- **bed-blocking-door**
  - 1× layout errors: in_wall: {"key":"in_wall:f8+w4","piece":{"bounds":[[0,5
- **ergonomics-review**
  - 1× score 0 (it was 24)
  - 1× score 13 (it was 24)
  - 1× score 22 (it was 24)
- **fitted-wardrobe**
  - 13× layout errors: opens_into: {"against":{"bounds":[[-7.5,292.5],[357.5,3
  - 1× accepted findings instead of fixing them: overlap:layout
- **home-office**
  - 1× layout errors: in_wall: {"key":"in_wall:f12+w2","piece":{"bounds":[[23
- **kitchen-cut-list**
  - 2× layout errors: opens_into: {"against":{"bounds":[[292.5,-7.5],[307.5,2
  - 1× fridge: 0 (needs 1)
  - 1× layout errors: blocks_window: {"by":{"bounds":[[148.8,9],[151.2,28.3]]
- **laundry**
  - 2× layout errors: opens_into: {"against":{"bounds":[[-7.5,-7.5],[7.5,202.
  - 1× accepted findings instead of fixing them: opens_into:f6+w4
  - 1× accepted findings instead of fixing them: opens_into:f7+w3
- **living-room**
  - 16× no TV
- **single-storey-house**
  - 2× rooms missing of size (m) ["3.5 × 4"]; there are (m²) ["Sala 20.0", "C
  - 2× rooms missing of size (m) ["5 × 4", "3 × 4", "3.5 × 4", "3.5 × 4", "2
  - 1× rooms missing of size (m) ["3 × 4"]; there are (m²) ["Quarto 1 13.0",
- **two-bedroom-apartment**
  - 6× doors: 4 (needs 5)
