//! The matrix report: by configuration and by task, success rate, p50 and p90
//! cost, steps and cache; and the gate to the next stage with the model
//! recommendation.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use newera_agent::pricing::usd;
use serde::{Deserialize, Serialize};

/// One configuration of the matrix.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub(crate) struct Cell {
    pub(crate) model: String,
    pub(crate) effort: String,
    /// Tool search with `defer_loading`.
    pub(crate) defer: bool,
    /// The system prompt: `current` or `baseline`.
    #[serde(default = "current_prompt", skip_serializing_if = "is_current")]
    pub(crate) prompt: String,
    /// Old tool results cleared by the provider (context editing).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) clear: bool,
}

fn current_prompt() -> String {
    "current".to_owned()
}

fn is_current(prompt: &String) -> bool {
    prompt == "current"
}

impl Cell {
    /// The version of the prompt this cell runs today.
    fn prompt_version(&self) -> &'static str {
        if self.prompt == "baseline" {
            crate::prompts::BASELINE_VERSION
        } else {
            newera_agent::PROMPT_VERSION
        }
    }

    pub(crate) fn label(&self) -> String {
        let model = self
            .model
            .trim_start_matches("claude-")
            .replace("-5-5", " 5.5");
        let mut label = format!(
            "{model} · {} · {}",
            self.effort,
            if self.defer { "search" } else { "all" }
        );
        if !is_current(&self.prompt) {
            label.push_str(" · ");
            label.push_str(&self.prompt);
        }
        if self.clear {
            label.push_str(" · clear");
        }
        label
    }
}

/// One run: one task, in one configuration, in one repetition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Run {
    pub(crate) task: String,
    pub(crate) cell: Cell,
    pub(crate) rep: u32,
    pub(crate) passed: bool,
    pub(crate) failures: Vec<String>,
    pub(crate) finish: serde_json::Value,
    pub(crate) steps: u32,
    pub(crate) tool_calls: u32,
    pub(crate) tool_errors: u32,
    pub(crate) input: u64,
    pub(crate) cache_read: u64,
    pub(crate) cache_write: u64,
    pub(crate) output: u64,
    pub(crate) cost_micro: u64,
    pub(crate) seconds: f64,
    pub(crate) tools_used: Vec<String>,
    pub(crate) summary: String,
    /// The system prompt the run used (`newera_agent::PROMPT_VERSION`).
    #[serde(default = "first_prompt")]
    pub(crate) prompt_version: String,
    /// The project the run left, under `projects/`. A run cut by the cap
    /// keeps its own, so the retry that measures the same key does not
    /// overwrite it. Runs recorded without one used the key's file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) project: Option<String>,
    /// The grading it was judged by (`checks::CHECKS`); runs recorded
    /// before it was kept were judged by the first.
    #[serde(default = "first_checks")]
    pub(crate) checks: u32,
}

fn first_checks() -> u32 {
    1
}

impl Run {
    /// The configuration the run measured: its cell, with the prompt named by
    /// the version the run used when that is not the one the cell runs today.
    /// A change to the prompt makes a new configuration: the runs of the old
    /// one neither stand in for it nor mix with it.
    pub(crate) fn measured(&self) -> Cell {
        let mut cell = self.cell.clone();
        if self.prompt_version != cell.prompt_version() {
            cell.prompt.clone_from(&self.prompt_version);
        }
        cell
    }
}

/// Runs recorded before the prompt carried a version ran with the first one.
fn first_prompt() -> String {
    "2026-12-05".to_owned()
}

/// The value at percentile `p` (0 to 100), by nearest rank.
pub(crate) fn percentile(values: &[u64], p: u32) -> u64 {
    if values.is_empty() {
        return 0;
    }
    let mut v = values.to_vec();
    v.sort_unstable();
    let rank = (u64::from(p) * v.len() as u64).div_ceil(100).max(1);
    v[usize::try_from(rank - 1).unwrap_or(0).min(v.len() - 1)]
}

/// The summary of one configuration.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct CellSummary {
    pub(crate) cell: Cell,
    pub(crate) label: String,
    pub(crate) runs: usize,
    pub(crate) passed: usize,
    pub(crate) pass_rate: f64,
    pub(crate) cost_p50_usd: f64,
    pub(crate) cost_p90_usd: f64,
    pub(crate) steps_p50: u64,
    pub(crate) steps_p90: u64,
    pub(crate) cache_read_mean: u64,
    pub(crate) cache_write_mean: u64,
    /// Share of the input read from the cache, over every run.
    pub(crate) cache_hit: f64,
    pub(crate) finishes: BTreeMap<String, usize>,
    pub(crate) spent_usd: f64,
    /// Whether the configuration ran every task in every repetition: only then
    /// does it enter the gate. Incomplete, its numbers are provisional.
    pub(crate) complete: bool,
}

#[allow(clippy::cast_precision_loss)]
fn ratio(a: u64, b: u64) -> f64 {
    if b == 0 { 0.0 } else { a as f64 / b as f64 }
}

fn finish_name(v: &serde_json::Value) -> String {
    v.get("kind")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("?")
        .to_owned()
}

pub(crate) fn summarize(cell: &Cell, runs: &[&Run]) -> CellSummary {
    let costs: Vec<u64> = runs.iter().map(|r| r.cost_micro).collect();
    let steps: Vec<u64> = runs.iter().map(|r| u64::from(r.steps)).collect();
    let passed = runs.iter().filter(|r| r.passed).count();
    let n = runs.len() as u64;
    let read: u64 = runs.iter().map(|r| r.cache_read).sum();
    let prompt: u64 = runs
        .iter()
        .map(|r| r.input + r.cache_read + r.cache_write)
        .sum();
    let mut finishes = BTreeMap::new();
    for r in runs {
        *finishes.entry(finish_name(&r.finish)).or_insert(0) += 1;
    }
    CellSummary {
        cell: cell.clone(),
        label: cell.label(),
        runs: runs.len(),
        passed,
        pass_rate: ratio(passed as u64, n),
        cost_p50_usd: usd(percentile(&costs, 50)),
        cost_p90_usd: usd(percentile(&costs, 90)),
        steps_p50: percentile(&steps, 50),
        steps_p90: percentile(&steps, 90),
        cache_read_mean: read.checked_div(n).unwrap_or(0),
        cache_write_mean: runs
            .iter()
            .map(|r| r.cache_write)
            .sum::<u64>()
            .checked_div(n)
            .unwrap_or(0),
        cache_hit: ratio(read, prompt),
        finishes,
        spent_usd: usd(costs.iter().sum()),
        complete: false,
    }
}

/// The gate to the next stage: at least 80% success and a p90 cost below
/// US$ 1.00 per task.
pub(crate) const GATE_PASS_RATE: f64 = 0.8;
pub(crate) const GATE_P90_USD: f64 = 1.0;

#[derive(Debug, Clone, Serialize)]
pub(crate) struct Report {
    pub(crate) generated: String,
    pub(crate) prices_checked: String,
    pub(crate) cap_usd: f64,
    /// What the recorded runs cost, by the answers that came back.
    pub(crate) spent_usd: f64,
    /// What counted against the cap: the spend journal, which also holds the
    /// worst case of calls whose answer was lost and the calls of sessions
    /// that never finished. Never less than `spent_usd`.
    pub(crate) counted_usd: f64,
    pub(crate) runs: usize,
    /// Runs judged by an older grading than the current one: `recheck`
    /// grades them again.
    pub(crate) stale_grades: usize,
    pub(crate) cells: Vec<CellSummary>,
    /// By task, by configuration: `[passes, runs, p50 cost in US$]`.
    pub(crate) tasks: BTreeMap<String, BTreeMap<String, (usize, usize, f64)>>,
    /// The most common failures of each task.
    pub(crate) failures: BTreeMap<String, Vec<(String, usize)>>,
    /// The configurations that pass the gate, cheapest first.
    pub(crate) gate: Vec<String>,
    pub(crate) recommendation: Option<String>,
}

/// Whether the run was cut by the benchmark's spending cap: it measures the
/// budget, not the agent, and stays out of the success figures.
pub(crate) fn cut_by_budget(run: &Run) -> bool {
    finish_name(&run.finish) == "budget"
}

/// Builds the report. `tasks` are every task of the benchmark: a configuration
/// is complete only if it ran each of them in each repetition (up to the
/// highest repetition any run reached).
pub(crate) fn build(
    all: &[Run],
    tasks: &[&str],
    cap_usd: f64,
    prices_checked: &str,
    generated: &str,
) -> Report {
    let reps = all.iter().map(|r| r.rep).max().unwrap_or(0);
    let spent_usd = usd(all.iter().map(|r| r.cost_micro).sum());
    let runs: Vec<Run> = all.iter().filter(|r| !cut_by_budget(r)).cloned().collect();
    let runs = runs.as_slice();
    let mut by_cell: BTreeMap<Cell, Vec<&Run>> = BTreeMap::new();
    for r in runs {
        by_cell.entry(r.measured()).or_default().push(r);
    }
    let cells: Vec<CellSummary> = by_cell
        .iter()
        .map(|(c, rs)| {
            let mut summary = summarize(c, rs);
            summary.complete = reps > 0
                && tasks
                    .iter()
                    .all(|t| (1..=reps).all(|rep| rs.iter().any(|r| r.task == *t && r.rep == rep)));
            summary
        })
        .collect();

    let mut tasks: BTreeMap<String, BTreeMap<String, (usize, usize, f64)>> = BTreeMap::new();
    let mut by_task_cell: BTreeMap<(String, Cell), Vec<&Run>> = BTreeMap::new();
    for r in runs {
        by_task_cell
            .entry((r.task.clone(), r.measured()))
            .or_default()
            .push(r);
    }
    for ((task, cell), rs) in &by_task_cell {
        let costs: Vec<u64> = rs.iter().map(|r| r.cost_micro).collect();
        tasks.entry(task.clone()).or_default().insert(
            cell.label(),
            (
                rs.iter().filter(|r| r.passed).count(),
                rs.len(),
                usd(percentile(&costs, 50)),
            ),
        );
    }

    let mut failures: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for r in runs.iter().filter(|r| !r.passed) {
        for f in &r.failures {
            // The start of a failure groups the similar ones.
            let key: String = f.chars().take(70).collect::<String>().trim_end().to_owned();
            *failures
                .entry(r.task.clone())
                .or_default()
                .entry(key)
                .or_insert(0) += 1;
        }
    }
    let failures = failures
        .into_iter()
        .map(|(task, counts)| {
            let mut v: Vec<(String, usize)> = counts.into_iter().collect();
            v.sort_by_key(|e| std::cmp::Reverse(e.1));
            v.truncate(3);
            (task, v)
        })
        .collect();

    let mut passing: Vec<&CellSummary> = cells
        .iter()
        .filter(|c| c.complete && c.pass_rate >= GATE_PASS_RATE && c.cost_p90_usd < GATE_P90_USD)
        .collect();
    passing.sort_by(|a, b| {
        a.cost_p50_usd
            .total_cmp(&b.cost_p50_usd)
            .then(b.pass_rate.total_cmp(&a.pass_rate))
    });
    Report {
        generated: generated.to_owned(),
        prices_checked: prices_checked.to_owned(),
        cap_usd,
        spent_usd,
        counted_usd: spent_usd,
        stale_grades: all
            .iter()
            .filter(|r| r.checks < crate::checks::CHECKS)
            .count(),
        runs: runs.len(),
        gate: passing.iter().map(|c| c.label.clone()).collect(),
        recommendation: passing.first().map(|c| c.label.clone()),
        cells,
        tasks,
        failures,
    }
}

fn money(v: f64) -> String {
    format!("US$ {v:.4}")
}

pub(crate) fn markdown(r: &Report) -> String {
    let mut md = String::new();
    let _ = writeln!(md, "# Stage 0: the assistant's success rate and cost\n");
    let _ = write!(
        md,
        "Generated {} · prices of {} · {} runs · estimated spend US$ {:.2} of US$ {:.2}",
        r.generated, r.prices_checked, r.runs, r.spent_usd, r.cap_usd
    );
    if r.counted_usd > r.spent_usd + 0.005 {
        let _ = write!(
            md,
            " · US$ {:.2} counted against the cap, with the calls whose answer was lost and the sessions that never finished",
            r.counted_usd
        );
    }
    md.push_str("\n\n");
    if r.stale_grades > 0 {
        let _ = writeln!(
            md,
            "{} runs were graded by older checks than these: `recheck` grades the kept projects again before comparing.\n",
            r.stale_grades
        );
    }
    let _ = writeln!(md, "## By configuration\n");
    let _ = writeln!(
        md,
        "| Configuration | Success | p50 cost | p90 cost | Steps p50/p90 | Cache read (mean) | Cache written (mean) | Input from cache | End | Spent |"
    );
    let _ = writeln!(md, "|---|---|---|---|---|---|---|---|---|---|");
    for c in &r.cells {
        let finishes: Vec<String> = c.finishes.iter().map(|(k, v)| format!("{k} {v}")).collect();
        let _ = writeln!(
            md,
            "| {}{} | {}/{} ({:.0}%) | {} | {} | {}/{} | {} | {} | {:.0}% | {} | US$ {:.2} |",
            c.label,
            if c.complete { "" } else { " (provisional)" },
            c.passed,
            c.runs,
            c.pass_rate * 100.0,
            money(c.cost_p50_usd),
            money(c.cost_p90_usd),
            c.steps_p50,
            c.steps_p90,
            c.cache_read_mean,
            c.cache_write_mean,
            c.cache_hit * 100.0,
            finishes.join(", "),
            c.spent_usd
        );
    }
    let _ = writeln!(md, "\n## Gate to stage 1\n");
    let _ = writeln!(
        md,
        "Success ≥ {:.0}% and p90 cost < US$ {:.2} per task, with every task in every repetition.\n",
        GATE_PASS_RATE * 100.0,
        GATE_P90_USD
    );
    if r.gate.is_empty() {
        let _ = writeln!(md, "No configuration passed.");
    } else {
        for label in &r.gate {
            let _ = writeln!(md, "- {label}");
        }
        if let Some(best) = &r.recommendation {
            let _ = writeln!(
                md,
                "\nThe cheapest that passes (the default candidate, A7): **{best}**."
            );
        }
    }
    let labels: Vec<&String> = r.cells.iter().map(|c| &c.label).collect();
    let _ = writeln!(md, "\n## By task\n");
    let _ = writeln!(
        md,
        "Passes/runs · p50 cost.\n\n| Task | {} |",
        labels
            .iter()
            .map(|l| l.as_str())
            .collect::<Vec<_>>()
            .join(" | ")
    );
    let _ = writeln!(md, "|---|{}", "---|".repeat(labels.len()));
    for (task, by_cell) in &r.tasks {
        let cols: Vec<String> = labels
            .iter()
            .map(|l| {
                by_cell.get(*l).map_or("—".to_owned(), |(ok, n, p50)| {
                    format!("{ok}/{n} · {p50:.3}")
                })
            })
            .collect();
        let _ = writeln!(md, "| {task} | {} |", cols.join(" | "));
    }
    if !r.failures.is_empty() {
        let _ = writeln!(md, "\n## Most common failures\n");
        for (task, list) in &r.failures {
            let _ = writeln!(md, "- **{task}**");
            for (why, n) in list {
                let _ = writeln!(md, "  - {n}× {}", why.replace('|', "/"));
            }
        }
    }
    md
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(task: &str, model: &str, passed: bool, cost: u64) -> Run {
        Run {
            task: task.into(),
            cell: Cell {
                model: model.into(),
                effort: "low".into(),
                defer: false,
                prompt: current_prompt(),
                clear: false,
            },
            rep: 1,
            passed,
            failures: if passed {
                vec![]
            } else {
                vec!["layout errors".into()]
            },
            finish: serde_json::json!({"kind": "done"}),
            steps: 10,
            tool_calls: 9,
            tool_errors: 0,
            input: 1000,
            cache_read: 9000,
            cache_write: 0,
            output: 500,
            cost_micro: cost,
            seconds: 1.0,
            tools_used: vec![],
            summary: String::new(),
            prompt_version: newera_agent::PROMPT_VERSION.to_owned(),
            project: None,
            checks: crate::checks::CHECKS,
        }
    }

    /// A run of an earlier prompt is a configuration of its own: it does not
    /// count for the prompt the cell runs now.
    #[test]
    fn an_older_prompt_is_another_configuration() {
        let mut old = run("t", "claude-haiku-5-5", true, 1000);
        old.prompt_version = first_prompt();
        let now = run("t", "claude-haiku-5-5", false, 1000);
        assert_ne!(old.measured(), now.measured());
        assert_eq!(now.measured(), now.cell);
        let r = build(&[old, now], &["t"], 30.0, "2026-12-05", "now");
        let labels: Vec<&str> = r.cells.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "haiku 5.5 · low · all · 2026-12-05",
                "haiku 5.5 · low · all"
            ]
        );
    }

    #[test]
    fn percentiles_by_nearest_rank() {
        let v: Vec<u64> = (1..=10).collect();
        assert_eq!(percentile(&v, 50), 5);
        assert_eq!(percentile(&v, 90), 9);
        assert_eq!(percentile(&[7], 90), 7);
        assert_eq!(percentile(&[], 50), 0);
    }

    /// The gate picks the cheapest of those that pass 80% with a p90 below
    /// US$ 1; the one that fails too often stays out, however cheap.
    #[test]
    fn the_gate_picks_the_cheapest_that_passes() {
        let mut runs = Vec::new();
        for i in 0..10 {
            runs.push(run("t", "claude-haiku-5-5", i < 5, 10_000));
            runs.push(run("t", "claude-sonnet-5-5", i < 9, 300_000));
        }
        let r = build(&runs, &["t"], 30.0, "2026-12-05", "now");
        assert_eq!(r.gate, vec!["sonnet 5.5 · low · all".to_owned()]);
        assert_eq!(r.recommendation.as_deref(), Some("sonnet 5.5 · low · all"));
        let md = markdown(&r);
        assert!(md.contains("| haiku 5.5 · low · all | 5/10 (50%)"), "{md}");
        assert!(md.contains("layout errors"), "{md}");
    }

    /// A configuration that did not run every task stays out of the gate,
    /// however good it looks.
    #[test]
    fn an_incomplete_cell_is_only_provisional() {
        let runs = vec![run("t", "claude-haiku-5-5", true, 1000)];
        let r = build(&runs, &["t", "u"], 30.0, "2026-12-05", "now");
        assert!(r.gate.is_empty());
        assert!(r.recommendation.is_none());
        assert!(markdown(&r).contains("(provisional)"));
    }
}
