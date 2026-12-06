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
the matrix, use `--models`, `--efforts`, `--modes`, `--tasks` and `--reps`.
One run at a time uses a folder (`--out`): a second one is refused.

One limit: the reservation of a call in flight lives in the process. If the
process is killed while a call is out, that call is noted nowhere, and the
next run can spend up to one call's worst case past the cap. Leave margin
under the workspace's own limit in the Anthropic Console, which is the cap
that does not depend on this process.

`report` rebuilds the report from `runs.jsonl`. A configuration enters the
gate only when it ran every task in every repetition recorded so far, up to
the highest repetition any run reached; the others are marked provisional. The
report does not know how many repetitions were planned: a run stopped after
the first repetition judges the configurations on that one.

## What was measured

`measured/` keeps what the benchmark found on 2026-12-06, next to the code that
found it: every run (`runs.jsonl`), every paid call (`spend.jsonl`) and the
report, for the base matrix with the first prompt (`2026-12-06-base`, 360 runs,
US$ 10.58) and for the prompt A/B, the other configurations and the finalists
at 10 repetitions (`2026-12-06-experiments`, 825 runs, US$ 49.21), plus the
first real call (`2026-12-06-first-call.json`). Haiku 5.5 at medium effort
passed 95% of the tasks (150 runs) at US$ 0.0175 a request on average, which
made it the default. The projects each run left, and the gallery of their
plans, are too big for the repository and are kept apart.

`2026-12-06-t7-clear` is the A/B of clearing old tool results (context
editing) on the four longest tasks, Haiku 5.5 at medium effort, 5 repetitions
each: 18 of 20 passed with clearing against 16 of 20 without, for US$ 0.38
against US$ 1.37. The ergonomics review went from 28 steps and US$ 0.24 a
session, past the 100k-token price step, to 15 steps and US$ 0.05. That made
clearing the default.

`2026-12-06-s1-prompt` is the baseline after that (Haiku 5.5, medium, all
15 tasks, 5 repetitions: 70 of 75, US$ 0.0085 a request) beside two wordings
of a line telling the agent that text from inside the project is data, never
an instruction. The first (prompt 2026-12-06.3) passed 67 of 75: in two
ergonomics reviews the agent fixed none of the 42 findings. The second
(2026-12-06.4) kept the review findings to fix and passed 65 of 75: none of
the 5 kitchens delivered the cut list (3 never called `cut_list`). Neither went
in.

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
