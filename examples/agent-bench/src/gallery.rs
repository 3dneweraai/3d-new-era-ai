//! A page to look at what the agent drew, run by run.
//!
//! Numbers say how often a configuration passed; they do not show what a
//! passing plan looks like, or how close a failing one came. `gallery` draws
//! the plan every run left (`projects/`) with the editor's own `render_plan`
//! and writes `gallery/index.html`: one row per task, one column per
//! configuration, a green or red frame per run, and on a click the request,
//! what the agent said, why the check failed, the cost and the tools it used.

use std::fmt::Write as _;
use std::path::Path;

use anyhow::Context as _;
use base64::Engine as _;
use newera_agent::ResultPart;
use serde_json::json;

use crate::report::Run;
use crate::tasks::TASKS;

/// The width and height of every plan drawn, in pixels.
const SIZE: (u32, u32) = (560, 420);

/// Draws every kept project and writes the page. Plans already drawn are
/// kept, so running it again only draws what is new.
pub(crate) fn write(out: &Path, runs: &[Run]) -> anyhow::Result<()> {
    let dir = out.join("gallery");
    std::fs::create_dir_all(&dir)?;
    let mut entries = Vec::new();
    let mut drawn = 0;
    for run in runs {
        let kept = crate::kept_project(out, run);
        let Some(stem) = kept.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let image = format!("{stem}.png");
        let target = dir.join(&image);
        if kept.exists() && !target.exists() {
            if let Err(why) = draw(&kept, &target) {
                eprintln!("{}: {why:#}", kept.display());
            } else {
                drawn += 1;
            }
        }
        entries.push(json!({
            "task": run.task,
            "config": run.measured().label(),
            "rep": run.rep,
            "passed": run.passed,
            "failures": run.failures,
            "finish": run.finish.get("kind"),
            "steps": run.steps,
            "tools": run.tools_used,
            "cost": newera_agent::pricing::usd(run.cost_micro),
            "seconds": run.seconds.round(),
            "summary": run.summary,
            "image": target.exists().then_some(image),
            "project": format!("../projects/{stem}.newera"),
        }));
    }
    let requests: serde_json::Map<String, serde_json::Value> = TASKS
        .iter()
        .map(|t| (t.id.to_owned(), json!(t.request)))
        .collect();
    let page = PAGE
        .replace("__RUNS__", &script_safe(&serde_json::to_string(&entries)?))
        .replace(
            "__REQUESTS__",
            &script_safe(&serde_json::to_string(&requests)?),
        );
    std::fs::write(dir.join("index.html"), page)?;
    let mut said = String::new();
    let _ = write!(
        said,
        "gallery: {} ({} runs, {drawn} plans drawn now)",
        dir.join("index.html").display(),
        entries.len()
    );
    eprintln!("{said}");
    Ok(())
}

/// JSON that can sit inside a `<script>`: what the agent said may hold
/// `</script>` or `<!--`, which the HTML parser reads before any JavaScript
/// runs. `\u003c` is the same character to JSON and nothing to HTML.
fn script_safe(json: &str) -> String {
    json.replace('<', "\\u003c")
}

/// One plan, drawn by the editor's `render_plan`, written as a PNG.
fn draw(project: &Path, target: &Path) -> anyhow::Result<()> {
    let mut doc = newera_core::Document::new(newera_core::Home::default());
    newera_sh3d::open_file(&mut doc, project).map_err(anyhow::Error::msg)?;
    let doc = newera_core::SharedDocument::new(doc);
    let outcome = newera_agent::tools::run(&doc, "render_plan", json!({"w": SIZE.0, "h": SIZE.1}));
    anyhow::ensure!(!outcome.is_error, "render_plan: {}", outcome.text());
    let data = outcome
        .content
        .iter()
        .find_map(|p| match p {
            ResultPart::Image { data, .. } => Some(data),
            ResultPart::Text(_) => None,
        })
        .context("render_plan answered without an image")?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(data)?;
    std::fs::write(target, bytes)?;
    Ok(())
}

/// The page: data in, everything else in the browser.
const PAGE: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>agent-bench · what the assistant drew</title>
<style>
  :root { color-scheme: light dark; --ok: #2f9e44; --bad: #e03131; --ink: #1f2328; --dim: #6e7781; --bg: #f6f8fa; --card: #fff; }
  @media (prefers-color-scheme: dark) { :root { --ink: #e6edf3; --dim: #8b949e; --bg: #0d1117; --card: #161b22; } }
  body { margin: 0; font: 14px/1.45 system-ui, sans-serif; background: var(--bg); color: var(--ink); }
  header { padding: 16px 20px 8px; }
  h1 { font-size: 18px; margin: 0 0 4px; }
  .muted { color: var(--dim); }
  .bar { display: flex; gap: 8px; flex-wrap: wrap; padding: 0 20px 12px; align-items: center; }
  select, label { font: inherit; }
  table { border-collapse: separate; border-spacing: 6px; margin: 0 14px 40px; }
  th { text-align: left; font-weight: 600; font-size: 12px; color: var(--dim); vertical-align: bottom; max-width: 220px; }
  th.task { position: sticky; left: 0; background: var(--bg); min-width: 170px; }
  td { vertical-align: top; background: var(--card); border-radius: 8px; padding: 6px; }
  td.task { position: sticky; left: 0; z-index: 1; font-weight: 600; background: var(--bg); }
  .rate { font-size: 12px; color: var(--dim); margin-bottom: 4px; }
  .thumbs { display: grid; grid-template-columns: repeat(5, 44px); gap: 4px; }
  .thumb { width: 44px; height: 33px; object-fit: cover; border: 3px solid var(--ok); border-radius: 4px; cursor: pointer; background: #fff; }
  .thumb.bad { border-color: var(--bad); }
  .noimg { width: 44px; height: 33px; display: grid; place-items: center; font-size: 11px; border-radius: 4px; cursor: pointer; border: 3px solid var(--bad); }
  dialog { max-width: min(980px, 95vw); border: none; border-radius: 12px; padding: 0; background: var(--card); color: var(--ink); }
  dialog::backdrop { background: rgb(0 0 0 / .55); }
  .modal { display: grid; grid-template-columns: minmax(0, 560px) minmax(0, 1fr); gap: 16px; padding: 16px; }
  @media (max-width: 800px) { .modal { grid-template-columns: 1fr; } }
  .modal img { width: 100%; border-radius: 8px; background: #fff; }
  .badge { display: inline-block; padding: 2px 8px; border-radius: 99px; color: #fff; font-weight: 600; font-size: 12px; }
  .badge.ok { background: var(--ok); } .badge.bad { background: var(--bad); }
  pre { white-space: pre-wrap; word-break: break-word; font: 12px/1.4 ui-monospace, monospace; background: var(--bg); padding: 8px; border-radius: 6px; max-height: 260px; overflow: auto; }
  .close { float: right; font-size: 20px; border: none; background: none; color: var(--ink); cursor: pointer; }
</style>
</head>
<body>
<header>
  <h1>What the assistant drew</h1>
  <div class="muted">Each square is one run: the plan the agent left, framed green when every check passed and red when one failed. Click one for the request, the agent's answer, why it failed, its cost and the tools it called.</div>
</header>
<div class="bar">
  <label>Show <select id="filter"><option value="all">every run</option><option value="bad">failures only</option></select></label>
  <span class="muted" id="totals"></span>
</div>
<table id="grid"></table>
<dialog id="dlg"></dialog>
<script>
const RUNS = __RUNS__;
const REQUESTS = __REQUESTS__;
const esc = s => String(s ?? '').replace(/[&<>"]/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
const configs = [...new Set(RUNS.map(r => r.config))].sort();
const tasks = [...new Set(RUNS.map(r => r.task))].sort();
function draw() {
  const only = document.getElementById('filter').value === 'bad';
  let html = '<tr><th class="task">task</th>' + configs.map(c => `<th>${esc(c)}</th>`).join('') + '</tr>';
  for (const t of tasks) {
    html += `<tr><td class="task" title="${esc(REQUESTS[t])}">${esc(t)}</td>`;
    for (const c of configs) {
      const rs = RUNS.filter(r => r.task === t && r.config === c).sort((a, b) => a.rep - b.rep);
      if (!rs.length) { html += '<td></td>'; continue; }
      const ok = rs.filter(r => r.passed).length;
      const shown = only ? rs.filter(r => !r.passed) : rs;
      html += `<td><div class="rate">${ok}/${rs.length}</div><div class="thumbs">` + shown.map(r => {
        const i = RUNS.indexOf(r);
        return r.image
          ? `<img loading="lazy" class="thumb ${r.passed ? '' : 'bad'}" src="${esc(r.image)}" data-i="${i}" alt="">`
          : `<div class="noimg" data-i="${i}">?</div>`;
      }).join('') + '</div></td>';
    }
    html += '</tr>';
  }
  document.getElementById('grid').innerHTML = html;
  const ok = RUNS.filter(r => r.passed).length;
  document.getElementById('totals').textContent = `${RUNS.length} runs · ${ok} passed · ${RUNS.length - ok} failed`;
}
document.getElementById('filter').onchange = draw;
document.getElementById('grid').onclick = e => {
  const i = e.target.dataset.i; if (i === undefined) return;
  const r = RUNS[i];
  const dlg = document.getElementById('dlg');
  dlg.innerHTML = `<div class="modal"><div>${r.image ? `<img src="${esc(r.image)}" alt="">` : '<p class="muted">No plan drawn.</p>'}
    <p class="muted"><a href="${esc(r.project)}">${esc(r.project.split('/').pop())}</a> opens in 3D New Era AI.</p></div>
    <div><button class="close" onclick="this.closest('dialog').close()">×</button>
    <span class="badge ${r.passed ? 'ok' : 'bad'}">${r.passed ? 'passed' : 'failed'}</span>
    <h3 style="margin:8px 0 2px">${esc(r.task)} · #${r.rep}</h3>
    <div class="muted">${esc(r.config)} · ${r.steps} steps · US$ ${r.cost.toFixed(4)} · ${r.seconds} s · ended ${esc(r.finish)}</div>
    <h4>Request</h4><pre>${esc(REQUESTS[r.task])}</pre>
    ${r.failures.length ? `<h4>Why it failed</h4><pre>${esc(r.failures.join('\n'))}</pre>` : ''}
    <h4>What the agent said</h4><pre>${esc(r.summary)}</pre>
    <h4>Tools, in order</h4><pre>${esc(r.tools.join(' → '))}</pre></div></div>`;
  dlg.showModal();
};
draw();
</script>
</body>
</html>
"#;

#[cfg(test)]
mod tests {
    use super::script_safe;

    /// What the agent said cannot close the page's script.
    #[test]
    fn a_summary_cannot_close_the_script() {
        let said = serde_json::to_string(
            &serde_json::json!({"summary": "</script><script>alert(1)</script>"}),
        )
        .unwrap();
        let safe = script_safe(&said);
        assert!(!safe.contains('<'), "{safe}");
        let back: serde_json::Value = serde_json::from_str(&safe).unwrap();
        assert_eq!(back["summary"], "</script><script>alert(1)</script>");
    }
}
