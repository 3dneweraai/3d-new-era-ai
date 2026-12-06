//! `agent-bench`: runs the task benchmark over the matrix of configurations
//! and writes the success-and-cost report (stage 0 of the built-in assistant).
//!
//! ```text
//! cargo run -p agent-bench --release -- estimate          # what it should cost, no network
//! cargo run -p agent-bench --release -- run --yes         # runs it (spends real money)
//! cargo run -p agent-bench --release -- report            # rebuilds the report of what ran
//! ```
//!
//! `run` stops by itself before a call that could go past the cap
//! (`--max-usd`, US$ 30 by default): every call reserves its worst case before
//! it goes out. Runs go to `results/runs.jsonl` as they finish, and running
//! again picks up where it stopped. The order is by repetition, then by
//! configuration from the cheapest, then by task: if the cap is reached, the
//! configurations that ran did every task.

mod checks;
mod fixtures;
mod gallery;
mod prompts;
mod report;
mod tasks;

use std::collections::{HashSet, VecDeque};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use anyhow::Context as _;
use clap::{Parser, Subcommand};
use newera_agent::pricing::{ModelPrice, usd};
use newera_agent::provider::ErrorKind;
use newera_agent::session::Next;
use newera_agent::tools::ALWAYS_LOADED;
use newera_agent::{Budget, Config, Effort, Prices, Session, Usage};

use crate::report::{Cell, Run};
use crate::tasks::{Ctx, TASKS, Task};

#[derive(Debug, Parser)]
#[command(
    name = "agent-bench",
    about = "Success rate and cost of the AI assistant, task by task"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, clap::Args)]
struct Matrix {
    /// Models (by default, every model the agent uses).
    #[arg(long, value_delimiter = ',')]
    models: Vec<String>,
    /// Effort levels.
    #[arg(long, value_delimiter = ',', default_values_t = ["low".to_owned(), "medium".to_owned()])]
    efforts: Vec<String>,
    /// Tools: `all` (every tool loaded), `defer` (tool search with `defer_loading`).
    #[arg(long, value_delimiter = ',', default_values_t = ["all".to_owned(), "defer".to_owned()])]
    modes: Vec<String>,
    /// Only these tasks (ids).
    #[arg(long, value_delimiter = ',')]
    tasks: Vec<String>,
    /// System prompts: `current` (the agent's own) and `baseline` (the one
    /// the first matrix ran with).
    #[arg(long, value_delimiter = ',', default_values_t = ["current".to_owned()])]
    prompts: Vec<String>,
    /// Old tool results: `off` (kept, as the agent ships) or `on` (cleared by
    /// the provider past 60k input tokens, `Config::clear_tool_results`).
    #[arg(long, value_delimiter = ',', default_values_t = ["off".to_owned()])]
    clear: Vec<String>,
    /// Repetitions of each task in each configuration.
    #[arg(long, default_value_t = 3)]
    reps: u32,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Estimates what the matrix costs, without calling the API.
    Estimate {
        #[command(flatten)]
        matrix: Matrix,
    },
    /// Runs the matrix against the Anthropic API (`ANTHROPIC_API_KEY`).
    Run {
        #[command(flatten)]
        matrix: Matrix,
        /// Spending cap for the whole benchmark, in dollars.
        #[arg(long, default_value_t = 30.0)]
        max_usd: f64,
        /// Sessions at a time.
        #[arg(long, default_value_t = 4)]
        jobs: usize,
        /// The results folder.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Confirms that the benchmark spends real money.
        #[arg(long)]
        yes: bool,
    },
    /// Checks every run again on the project it left (`projects/`), without
    /// calling the API, and rewrites `runs.jsonl` and the report: what a
    /// stricter or fairer check would have said of the same work.
    Recheck {
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long, default_value_t = 30.0)]
        max_usd: f64,
    },
    /// Draws the plan every run left and writes `gallery/index.html`, a page
    /// to look at what the agent did, run by run.
    Gallery {
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Rebuilds the report from `runs.jsonl`.
    Report {
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long, default_value_t = 30.0)]
        max_usd: f64,
    },
}

/// The models the benchmark compares unless told otherwise: the two
/// candidates for the default. Opus runs on request, as the ceiling.
const BENCH_MODELS: [&str; 2] = ["claude-haiku-5-5", "claude-sonnet-5-5"];

fn default_out() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("results")
}

impl Matrix {
    fn cells(&self) -> anyhow::Result<Vec<Cell>> {
        let models: Vec<String> = if self.models.is_empty() {
            BENCH_MODELS.iter().map(|m| (*m).to_owned()).collect()
        } else {
            self.models.clone()
        };
        let prices = Prices::embedded();
        let mut cells = Vec::new();
        for model in &models {
            prices.check(model).map_err(anyhow::Error::msg)?;
            for effort in &self.efforts {
                effort.parse::<Effort>().map_err(anyhow::Error::msg)?;
                for mode in &self.modes {
                    anyhow::ensure!(
                        mode == "all" || mode == "defer",
                        "mode {mode}: all or defer"
                    );
                    for prompt in &self.prompts {
                        anyhow::ensure!(
                            prompt == "current" || prompt == "baseline",
                            "prompt {prompt}: current or baseline"
                        );
                        for clear in &self.clear {
                            anyhow::ensure!(
                                clear == "off" || clear == "on",
                                "clear {clear}: off or on"
                            );
                            cells.push(Cell {
                                model: model.clone(),
                                effort: effort.clone(),
                                defer: mode == "defer",
                                prompt: prompt.clone(),
                                clear: clear == "on",
                            });
                        }
                    }
                }
            }
        }
        Ok(cells)
    }

    fn tasks(&self) -> anyhow::Result<Vec<Task>> {
        if self.tasks.is_empty() {
            return Ok(TASKS.to_vec());
        }
        self.tasks
            .iter()
            .map(|id| {
                TASKS
                    .iter()
                    .find(|t| t.id == id)
                    .copied()
                    .with_context(|| format!("there is no task {id}"))
            })
            .collect()
    }

    /// Every run, in order: repetition, task, configuration.
    fn plan(&self) -> anyhow::Result<Vec<(u32, Task, Cell)>> {
        let cells = self.cells()?;
        let tasks = self.tasks()?;
        let mut plan = Vec::new();
        // A selector named twice (`--tasks bathroom,bathroom`) would pay for
        // the same measurement twice: each key goes in once.
        let mut planned = HashSet::new();
        // Repetition first, then configuration in the order `cells` lists
        // them (the cheaper model and effort first), then every task: when
        // the cap arrives, the configurations that ran have run whole, and
        // the gate can judge them.
        for rep in 1..=self.reps {
            for cell in &cells {
                for task in &tasks {
                    if planned.insert((rep, task.id, cell.clone())) {
                        plan.push((rep, *task, cell.clone()));
                    }
                }
            }
        }
        Ok(plan)
    }
}

/// Approximate tokens of a JSON text. Tool schemas are dense: the first real
/// call (2026-12-05) cached 38,959 tokens of system and tools whose text is
/// about 2.4 bytes per token, not the 4 of plain prose.
fn tokens(text: &str) -> u64 {
    (text.len() as u64 * 10).div_ceil(24)
}

/// The expected cost of a session, by a simple model: the first call writes
/// the system prompt and the tools to the cache; each later step reads that
/// prefix and the conversation so far, writes what came in since, and
/// produces output. The per-step numbers are conservative guesses, to be
/// replaced by measured ones.
fn estimate_session(price: &ModelPrice, cell: &Cell) -> (u64, u64) {
    let specs = newera_agent::tools::specs();
    let loaded: Vec<_> = specs
        .iter()
        .filter(|s| !cell.defer || ALWAYS_LOADED.contains(&s.name.as_str()))
        .map(|s| serde_json::json!([s.name, s.description, s.input_schema]))
        .collect();
    let prefix = tokens(&serde_json::to_string(&loaded).unwrap_or_default())
        + tokens(&newera_agent::system_prompt(cell.defer));
    // Measured in the first round (2026-12-05): 6 to 8 steps a session, 300
    // to 950 output tokens a step, thinking included; rounded up.
    let (steps, output) = if cell.effort == "low" {
        (8, 700)
    } else {
        (9, 1_000)
    };
    // With tool search, every tool found joins the conversation.
    let growth = if cell.defer { 3_500 } else { 2_500 };
    let mut total = 0;
    for step in 0..steps {
        let usage = if step == 0 {
            Usage {
                input: 300,
                cache_write: prefix,
                output,
                ..Usage::default()
            }
        } else {
            Usage {
                input: 300,
                cache_read: prefix + growth * step,
                cache_write: growth,
                output,
            }
        };
        total += price.cost_micro(&usage);
    }
    (total, prefix)
}

fn estimate(matrix: &Matrix) -> anyhow::Result<()> {
    let prices = Prices::embedded();
    let tasks = matrix.tasks()?.len() as u64;
    let reps = u64::from(matrix.reps);
    let mut grand = 0;
    println!(
        "Estimate (prices of {}), {tasks} tasks × {reps} repetitions per configuration:\n",
        prices.checked
    );
    println!("| Configuration | Prefix (tokens) | Per session | Whole configuration |");
    println!("|---|---|---|---|");
    for cell in matrix.cells()? {
        let price = prices.check(&cell.model).map_err(anyhow::Error::msg)?;
        let (session, prefix) = estimate_session(price, &cell);
        let all = session * tasks * reps;
        grand += all;
        println!(
            "| {} | {prefix} | US$ {:.3} | US$ {:.2} |",
            cell.label(),
            usd(session),
            usd(all)
        );
    }
    println!("\nEstimated total: US$ {:.2}", usd(grand));
    Ok(())
}

/// The cap of the whole benchmark, shared by the sessions running together.
#[derive(Debug)]
struct Shared {
    cap: u64,
    spent: u64,
    /// The worst case of the calls in flight.
    reserved: u64,
}

/// The spend journal: one line per paid call, written at once. A resumed
/// benchmark reads what was spent from it, not from the finished runs: a
/// session cut off midway also cost money.
#[derive(Debug)]
struct Journal(Mutex<std::fs::File>);

impl Journal {
    fn open(path: &Path) -> anyhow::Result<Self> {
        Ok(Self(Mutex::new(
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)?,
        )))
    }

    /// Notes what one call spent; when it cannot, the benchmark stops.
    fn spent(&self, task: &str, cell: &Cell, micro: u64) -> anyhow::Result<()> {
        let line = serde_json::to_string(&serde_json::json!({
            "task": task,
            "cell": cell,
            "micro": micro,
        }))?;
        let mut f = self
            .0
            .lock()
            .map_err(|_| anyhow::anyhow!("the spend journal is poisoned"))?;
        writeln!(f, "{line}").context("could not note the spend in spend.jsonl")?;
        f.flush()?;
        Ok(())
    }

    /// Everything spent so far, adding up the journal.
    fn total(path: &Path) -> anyhow::Result<u64> {
        if !path.exists() {
            return Ok(0);
        }
        let mut total = 0;
        for line in std::fs::read_to_string(path)?.lines() {
            // A line cut short (the process died while writing it) does not
            // void the others.
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                total += v
                    .get("micro")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0);
            }
        }
        Ok(total)
    }
}

/// The project a recorded run left: its own file, or for runs recorded
/// before they named one, the key's.
fn kept_project(out: &Path, run: &Run) -> PathBuf {
    run.project.as_ref().map_or_else(
        || project_path(out, &run.task, &run.cell, run.rep),
        |file| out.join("projects").join(file),
    )
}

/// Where the project a run left is kept, for `recheck` and for looking at it.
fn project_path(out: &Path, task: &str, cell: &Cell, rep: u32) -> PathBuf {
    out.join("projects").join(format!(
        "{task}__{}-{}-{}-{}{}__{rep}.newera",
        cell.model.trim_start_matches("claude-"),
        cell.effort,
        if cell.defer { "search" } else { "all" },
        cell.prompt,
        if cell.clear { "-clear" } else { "" }
    ))
}

#[allow(clippy::too_many_arguments)]
fn run_one(
    task: &Task,
    cell: &Cell,
    rep: u32,
    shared: &Mutex<Shared>,
    prices: &Prices,
    journal: &Journal,
    out: &Path,
) -> anyhow::Result<(Session, Vec<String>, f64, String)> {
    let effort: Effort = cell.effort.parse().map_err(anyhow::Error::msg)?;
    let mut config = Config::new(&cell.model, effort);
    config.defer_tools = cell.defer;
    config.clear_tool_results = cell.clear;
    if cell.prompt == "baseline" {
        config.role = Some((
            prompts::BASELINE_VERSION.to_owned(),
            prompts::BASELINE_ROLE.to_owned(),
        ));
    }
    let mut session = Session::new(config, prices, task.request).map_err(anyhow::Error::msg)?;
    let mut provider = newera_agent::http::Http::new(
        newera_agent::anthropic::Anthropic::from_env().map_err(anyhow::Error::msg)?,
    );
    let start = task.start.document();
    let doc = task.start.document();
    let clock = Instant::now();
    'calls: loop {
        // The money left for this session: the cap minus what was spent and
        // what the others have reserved.
        let reserve = session.next_call_worst_micro();
        loop {
            let mut s = shared
                .lock()
                .map_err(|_| anyhow::anyhow!("the budget is poisoned"))?;
            let settled = s.cap.saturating_sub(s.spent);
            let left = settled.saturating_sub(s.reserved);
            // Only the others' calls in flight stand in the way: they settle
            // for less than they reserved, as a rule, so this one waits for
            // them instead of ending a session the money would cover.
            if reserve > left && reserve <= settled && s.reserved > 0 {
                drop(s);
                std::thread::sleep(std::time::Duration::from_millis(250));
                continue;
            }
            let view = Budget {
                cap_micro: left,
                spent_micro: 0,
            };
            if let Next::Finished(_) = session.before_call(&view) {
                break 'calls;
            }
            s.reserved += reserve;
            break;
        }
        let sent = newera_agent::Provider::send(&mut provider, &session.request());
        let mut local = Budget {
            cap_micro: u64::MAX,
            spent_micro: 0,
        };
        // A key refused, a provider busy past the retries or a network down
        // say nothing of the agent: not a measurement, and the key stays to
        // be run again once fixed.
        let mut not_measured = None;
        let next = match sent {
            Ok(reply) => session.absorb(reply, &doc, &mut local, &mut |_| {}),
            Err(error) => {
                let (finish, added) = session.fail(&error);
                // A lost answer may have been charged: count the worst case.
                local.spent_micro += added;
                if matches!(
                    error.kind,
                    ErrorKind::Auth | ErrorKind::Busy | ErrorKind::Transport
                ) {
                    not_measured = Some(error.to_string());
                }
                Next::Finished(finish)
            }
        };
        {
            let mut s = shared
                .lock()
                .map_err(|_| anyhow::anyhow!("the budget is poisoned"))?;
            s.reserved = s.reserved.saturating_sub(reserve);
            s.spent += local.spent_micro;
        }
        if local.spent_micro > 0 {
            journal.spent(task.id, cell, local.spent_micro)?;
        }
        if let Some(why) = not_measured {
            anyhow::bail!("{why} (not recorded: it runs again on the next `run`)");
        }
        if let Next::Finished(_) = next {
            break;
        }
    }
    let seconds = clock.elapsed().as_secs_f64();
    let tools_used: Vec<String> = session
        .calls()
        .iter()
        .flat_map(|c| c.tools.iter().cloned())
        .collect();
    let summary = session.report().summary;
    let mut kept = project_path(out, task.id, cell, rep);
    // A session cut by the cap runs again under the same key: its project
    // is kept apart, so the retry does not overwrite it.
    if session.report().finish == newera_agent::Finish::Budget {
        let when = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        kept.set_extension(format!("cut-{when}.newera"));
    }
    let file = kept
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    if let Some(dir) = kept.parent() {
        std::fs::create_dir_all(dir)?;
    }
    newera_core::save_project_report(&doc.read(), &kept)
        .with_context(|| format!("could not keep {}", kept.display()))?;
    let failures = (task.check)(&Ctx {
        start: &start,
        end: &doc,
        tools_used: &tools_used,
        summary: &summary,
    });
    Ok((session, failures, seconds, file))
}

/// Checks every kept project again and rewrites the record. The old record
/// stays beside it as `runs.jsonl.before-recheck`.
fn recheck(out: &Path, cap: f64) -> anyhow::Result<()> {
    let log = out.join("runs.jsonl");
    let mut runs = read_runs(&log)?;
    let (mut checked, mut changed) = (0, 0);
    for run in &mut runs {
        let Some(task) = TASKS.iter().find(|t| t.id == run.task) else {
            continue;
        };
        let kept = kept_project(out, run);
        if !kept.exists() {
            continue;
        }
        let mut doc = newera_core::Document::new(newera_core::Home::default());
        newera_sh3d::open_file(&mut doc, &kept).map_err(anyhow::Error::msg)?;
        let end = newera_core::SharedDocument::new(doc);
        let start = task.start.document();
        let failures = (task.check)(&Ctx {
            start: &start,
            end: &end,
            tools_used: &run.tools_used,
            summary: &run.summary,
        });
        let done = run.finish.get("kind").and_then(serde_json::Value::as_str) == Some("done");
        let passed = failures.is_empty() && done;
        checked += 1;
        if passed != run.passed {
            changed += 1;
        }
        run.passed = passed;
        run.failures = failures;
        run.checks = checks::CHECKS;
    }
    std::fs::copy(&log, out.join("runs.jsonl.before-recheck"))?;
    let mut text = String::new();
    for run in &runs {
        text.push_str(&serde_json::to_string(run)?);
        text.push('\n');
    }
    // Written beside it and then put in its place: a write that fails midway
    // leaves the old log whole, and the backup is always of a whole log.
    let fresh = out.join("runs.jsonl.tmp");
    std::fs::write(&fresh, text)?;
    std::fs::rename(&fresh, &log)?;
    eprintln!("checked {checked} kept projects again; {changed} changed their verdict");
    write_report(out, cap)
}

fn read_runs(path: &Path) -> anyhow::Result<Vec<Run>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    std::fs::read_to_string(path)?
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).with_context(|| format!("a line of {}", path.display())))
        .collect()
}

fn write_report(out: &Path, cap: f64) -> anyhow::Result<()> {
    let runs = read_runs(&out.join("runs.jsonl"))?;
    let prices = Prices::embedded();
    let generated = std::process::Command::new("date")
        .arg("+%Y-%m-%d %H:%M")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default();
    let tasks: Vec<&str> = TASKS.iter().map(|t| t.id).collect();
    let mut r = report::build(&runs, &tasks, cap, &prices.checked, &generated);
    let journal = usd(Journal::total(&out.join("spend.jsonl"))?);
    r.counted_usd = r.spent_usd.max(journal);
    std::fs::write(out.join("report.json"), serde_json::to_string_pretty(&r)?)?;
    std::fs::write(out.join("report.md"), report::markdown(&r))?;
    eprintln!(
        "report: {} ({} runs, US$ {:.2})",
        out.join("report.md").display(),
        r.runs,
        r.spent_usd
    );
    Ok(())
}

fn run(matrix: &Matrix, max_usd: f64, jobs: usize, out: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(out)?;
    // One run per folder: two would each read the same spending and admit
    // calls against their own copy of what is left. The lock goes with the
    // process, however it ends.
    let lock = std::fs::File::create(out.join(".lock"))?;
    lock.try_lock().map_err(|_| {
        anyhow::anyhow!(
            "another run is using {}: wait for it, or use another --out",
            out.display()
        )
    })?;
    let log = out.join("runs.jsonl");
    let done = read_runs(&log)?;
    let journal_path = out.join("spend.jsonl");
    let recorded: u64 = done.iter().map(|r| r.cost_micro).sum();
    // Results from before the journal: what they cost goes into it first, so
    // the journal alone says what was spent from then on.
    if !journal_path.exists() && recorded > 0 {
        std::fs::write(
            &journal_path,
            format!(
                "{}\n",
                serde_json::json!({"adopted": "runs.jsonl", "micro": recorded})
            ),
        )?;
    }
    // What was spent comes from the journal, which notes every call at once;
    // runs only land when they finish.
    let already = Journal::total(&journal_path)?.max(recorded);
    let journal = Journal::open(&journal_path)?;
    // A session cut by the cap is not a measurement: it runs again when there
    // is budget (what it spent stays counted). A run of an earlier version of
    // the prompt measured that version, not the one the cell runs now.
    let seen: HashSet<(String, Cell, u32)> = done
        .iter()
        .filter(|r| !report::cut_by_budget(r))
        .map(|r| (r.task.clone(), r.measured(), r.rep))
        .collect();
    let queue: VecDeque<(u32, Task, Cell)> = matrix
        .plan()?
        .into_iter()
        .filter(|(rep, task, cell)| !seen.contains(&(task.id.to_owned(), cell.clone(), *rep)))
        .collect();
    let total = queue.len();
    let cap = Budget::usd(max_usd).cap_micro;
    eprintln!(
        "{total} runs to do ({} done already, US$ {:.2} spent); cap US$ {max_usd:.2}, {jobs} at a time",
        done.len(),
        usd(already)
    );
    let shared = Mutex::new(Shared {
        cap,
        spent: already,
        reserved: 0,
    });
    let queue = Mutex::new(queue);
    let file = Mutex::new(
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log)?,
    );
    let finished = Mutex::new(0usize);
    let prices = Prices::embedded();
    // The first error that prevents measuring (no key, no disk) stops everyone.
    let errors: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let halt = std::sync::atomic::AtomicBool::new(false);
    let stop = |why: String| {
        halt.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Ok(mut e) = errors.lock() {
            e.push(why);
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..jobs.max(1) {
            scope.spawn(|| {
                loop {
                    if halt.load(std::sync::atomic::Ordering::SeqCst) {
                        return;
                    }
                    let Some((rep, task, cell)) = queue.lock().ok().and_then(|mut q| q.pop_front())
                    else {
                        return;
                    };
                    // With no money left even to start, the benchmark is over.
                    if shared.lock().is_ok_and(|s| s.spent >= s.cap) {
                        return;
                    }
                    let (session, failures, seconds, project) =
                        match run_one(&task, &cell, rep, &shared, &prices, &journal, out) {
                            Ok(done) => done,
                            Err(e) => {
                                stop(format!("{} · {}: {e:#}", task.id, cell.label()));
                                return;
                            }
                        };
                    let r = session.report();
                    let budget_stop = r.finish == newera_agent::Finish::Budget;
                    let record = Run {
                        task: task.id.to_owned(),
                        cell: cell.clone(),
                        rep,
                        passed: failures.is_empty() && r.finish == newera_agent::Finish::Done,
                        failures,
                        finish: serde_json::to_value(&r.finish).unwrap_or_default(),
                        steps: r.steps,
                        tool_calls: r.tool_calls,
                        tool_errors: r.tool_errors,
                        input: r.usage.input,
                        cache_read: r.usage.cache_read,
                        cache_write: r.usage.cache_write,
                        output: r.usage.output,
                        cost_micro: r.cost_micro,
                        seconds,
                        tools_used: r.calls.iter().flat_map(|c| c.tools.clone()).collect(),
                        summary: r.summary.chars().take(4000).collect(),
                        prompt_version: r.prompt_version.clone(),
                        project: Some(project),
                        checks: checks::CHECKS,
                    };
                    let written = serde_json::to_string(&record)
                        .map_err(anyhow::Error::from)
                        .and_then(|line| {
                            let mut f = file
                                .lock()
                                .map_err(|_| anyhow::anyhow!("runs.jsonl is poisoned"))?;
                            writeln!(f, "{line}")?;
                            f.flush()?;
                            Ok(())
                        });
                    if let Err(e) = written {
                        stop(format!("could not write the run to runs.jsonl: {e:#}"));
                        return;
                    }
                    let n = finished.lock().map(|mut n| {
                        *n += 1;
                        *n
                    });
                    let spent = shared.lock().map(|s| s.spent).unwrap_or_default();
                    eprintln!(
                        "[{}/{total}] {} · {} · #{rep}: {} {} steps, US$ {:.4} (total US$ {:.2})",
                        n.unwrap_or_default(),
                        task.id,
                        cell.label(),
                        if record.passed { "✓" } else { "✗" },
                        record.steps,
                        usd(record.cost_micro),
                        usd(spent)
                    );
                    if budget_stop {
                        return;
                    }
                }
            });
        }
    });
    write_report(out, max_usd)?;
    let errors = errors.into_inner().unwrap_or_default();
    anyhow::ensure!(
        errors.is_empty(),
        "the benchmark stopped before the end:\n{}",
        errors.join("\n")
    );
    Ok(())
}

fn main() -> anyhow::Result<()> {
    match Cli::parse().command {
        Command::Estimate { matrix } => estimate(&matrix),
        Command::Run {
            matrix,
            max_usd,
            jobs,
            out,
            yes,
        } => {
            anyhow::ensure!(
                yes,
                "the benchmark spends real money: run `estimate` first and confirm with --yes"
            );
            run(&matrix, max_usd, jobs, &out.unwrap_or_else(default_out))
        }
        Command::Recheck { out, max_usd } => recheck(&out.unwrap_or_else(default_out), max_usd),
        Command::Gallery { out } => {
            let out = out.unwrap_or_else(default_out);
            gallery::write(&out, &read_runs(&out.join("runs.jsonl"))?)
        }
        Command::Report { out, max_usd } => write_report(&out.unwrap_or_else(default_out), max_usd),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The default matrix: 2 models × 2 efforts × 2 modes × 15 tasks × 3.
    #[test]
    fn the_default_matrix_is_the_planned_one() {
        let cli = Cli::try_parse_from(["agent-bench", "estimate"]).unwrap();
        let Command::Estimate { matrix } = cli.command else {
            panic!()
        };
        assert_eq!(matrix.cells().unwrap().len(), 8);
        assert_eq!(matrix.plan().unwrap().len(), 8 * 15 * 3);
        // By repetition: the first round covers the whole matrix before the second.
        let plan = matrix.plan().unwrap();
        assert!(plan[..120].iter().all(|(rep, _, _)| *rep == 1));
        // Within a round, one configuration runs every task before the next,
        // the cheapest first.
        assert!(plan[..15].iter().all(|(_, _, c)| c == &plan[0].2));
        assert_eq!(plan[0].2.model, "claude-haiku-5-5");
        assert_eq!(plan[0].2.effort, "low");
    }

    /// A model without a price stays out of the matrix (I9).
    #[test]
    fn a_model_without_price_is_refused() {
        let cli =
            Cli::try_parse_from(["agent-bench", "estimate", "--models", "claude-x-9"]).unwrap();
        let Command::Estimate { matrix } = cli.command else {
            panic!()
        };
        assert!(matrix.cells().is_err());
    }

    /// Tool search shrinks the prefix, and Sonnet costs more.
    #[test]
    fn the_estimate_moves_the_right_way() {
        let prices = Prices::embedded();
        let cell = |model: &str, defer| Cell {
            model: model.into(),
            effort: "low".into(),
            defer,
            prompt: "current".into(),
            clear: false,
        };
        let haiku = prices.get("claude-haiku-5-5").unwrap();
        let sonnet = prices.get("claude-sonnet-5-5").unwrap();
        let (all, prefix_all) = estimate_session(haiku, &cell("claude-haiku-5-5", false));
        let (_, prefix_defer) = estimate_session(haiku, &cell("claude-haiku-5-5", true));
        let (s, _) = estimate_session(sonnet, &cell("claude-sonnet-5-5", false));
        assert!(
            prefix_defer < prefix_all / 2,
            "{prefix_defer} vs {prefix_all}"
        );
        assert!(s > all * 10);
    }

    /// `run` without `--yes` does not go.
    #[test]
    fn running_needs_a_yes() {
        let cli = Cli::try_parse_from(["agent-bench", "run"]).unwrap();
        let Command::Run { yes, .. } = cli.command else {
            panic!()
        };
        assert!(!yes);
    }
}
