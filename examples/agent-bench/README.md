# agent-bench: the AI assistant's success rate and cost

The first stage of the built-in assistant measures, in the lab, what a design
session really costs and which model gets it right, before anybody uses the
assistant. This folder is the benchmark that takes that measurement.

- `src/tasks.rs`: 15 real design requests (a furnished bedroom, an apartment
  from measurements in words, a fitted kitchen with its cut list, an ergonomics
  review and its fixes, "make the living room brighter" in a finished
  project…), each with an automatic check of the result. The check asks the
  project itself: room areas, the pieces in place, `layout` without errors,
  lighting to the standard, ergonomics, the cut list. Accepting a finding
  instead of fixing it fails the task.
- `src/fixtures.rs` and `projects/`: where each task starts (empty, an empty
  bedroom, a house without lights, the browser editor's finished apartment).
- `src/main.rs`: the runner of the matrix {Haiku 5.5, Sonnet 5.5} × {effort
  low, medium} × {every tool loaded, tool search with `defer_loading`} × 3
  repetitions.
- `results/`: `runs.jsonl` (one line per run), `spend.jsonl` (one line per
  paid call), `report.md` and `report.json`.

## Running it

Running the benchmark spends real money. First, the estimate, with no network:

```sh
cargo run -p agent-bench --release -- estimate
```

Then, with a key from a workspace that has a spending limit in the Anthropic
Console:

```sh
export ANTHROPIC_API_KEY=...
cargo run -p agent-bench --release -- run --yes --max-usd 30
```

The runner reserves the worst case of every call before it goes out and stops
before going past `--max-usd`. Every paid call is noted in
`results/spend.jsonl` at once, and every run goes to `results/runs.jsonl` as it
finishes; running again picks up where it stopped, with what was already spent
counted. The order is by repetition, then by configuration from the cheapest,
then by task: if the cap is reached, the configurations that ran did every
task, and the repetitions that finished cover the whole matrix. For part of
the matrix, use `--models`,
`--efforts`, `--modes`, `--tasks` and `--reps`.

`report` rebuilds the report from `runs.jsonl`. A configuration enters the
gate only when it ran every task in every repetition; the others are marked
provisional.

## One session

```sh
cargo run -p newera -- agent "Desenhe um quarto de 4 × 5 m mobiliado" \
  --model claude-haiku-5-5 --effort medium --save bedroom.newera
```

Progress goes to stderr; the session's usage and cost, as JSON, to stdout.

## What the tests guarantee without a network

- no task passes on its starting project (the check measures the agent, not
  the project);
- the starting projects have the problem the task asks to solve;
- every model in the matrix has a price in the dated price table
  (`crates/newera-agent/prices.json`).
