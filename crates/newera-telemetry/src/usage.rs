//! Usage metrics, sent to Sentry: how much each part of the program is used,
//! what the assistant costs and how it ends, and what people do with the
//! request for support.
//!
//! Each one is a number with a few labels, never anything the person wrote or
//! drew. A label is one of a fixed set — a tool's name, a menu item's
//! Portuguese label, a mode, a provider, a model, how something ended — so
//! the metrics can be grouped by it without any of them naming a person, a
//! machine or a project. No installation id rides along either: a metric
//! answers "how much", and the count that tells installations apart is the
//! one in [`crate::analytics`].
//!
//! The metrics, and the question each one answers:
//!
//! | Metric | Kind | Labels | Question |
//! |---|---|---|---|
//! | `app.open` | counter | `mode`, `os`, `arch` | How many runs, in which mode and on what? |
//! | `tool.call` | counter | `tool`, `outcome`, `via` | Which tools are used, and which fail? |
//! | `tool.duration` | distribution (ms) | `tool`, `via` | Which tools are slow? |
//! | `editor.menu` | counter | `item` | What do people do in the window? |
//! | `assistant.session` | counter | `mode`, `provider`, `model`, `result`, `undone` | Does the assistant finish, and is its work kept? |
//! | `assistant.cost` | distribution (USD) | `mode`, `provider`, `model` | What does one request cost? |
//! | `assistant.tokens` | distribution | `kind`, `mode`, `model` | Where do the tokens go? |
//! | `assistant.steps` | distribution | `mode`, `result` | How long are the sessions? |
//! | `support.prompt` | counter | `action` | Does the request for support turn into support? |
//!
//! Everything goes through the switch the rest of this crate rides (the
//! transport drops it with telemetry off), and a run sends at most
//! [`MAX_PER_RUN`] of them, so a loop gone wrong cannot eat the plan's quota.

/// The most metrics one run of the program sends. A long day of work with an
/// agent is a few thousand tool calls; past this, a run is a loop.
pub const MAX_PER_RUN: u32 = 20_000;

/// Longest label value kept: a model name typed by the person could be any
/// length, and a label is for grouping, not for reading.
#[cfg(not(target_arch = "wasm32"))]
const MAX_LABEL: usize = 64;

/// A label value cut to [`MAX_LABEL`] characters.
#[cfg(not(target_arch = "wasm32"))]
fn label(value: &str) -> String {
    value.chars().take(MAX_LABEL).collect()
}

#[cfg(not(target_arch = "wasm32"))]
mod send {
    use std::sync::atomic::{AtomicU32, Ordering};

    pub(super) use sentry::metrics::{counter, distribution};
    pub(super) use sentry::protocol::Unit;

    /// Metrics sent by this run so far.
    static SENT: AtomicU32 = AtomicU32::new(0);

    /// Whether one more metric may go: telemetry on, and under the cap.
    pub(crate) fn allowed() -> bool {
        crate::enabled() && SENT.fetch_add(1, Ordering::Relaxed) < super::MAX_PER_RUN
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use send::allowed;

/// The app was started, in `mode` (`gui`, `serve`, `mcp`).
pub fn app_opened(mode: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    send::counter("app.open", 1)
        .attribute("mode", label(mode))
        .attribute("os", std::env::consts::OS)
        .attribute("arch", std::env::consts::ARCH)
        .capture();
    #[cfg(target_arch = "wasm32")]
    let _ = mode;
}

/// How a tool call ended, as a label.
#[cfg(not(target_arch = "wasm32"))]
fn outcome_name(outcome: crate::Outcome) -> &'static str {
    match outcome {
        crate::Outcome::Ok => "ok",
        crate::Outcome::Refused => "refused",
        crate::Outcome::Failed => "failed",
    }
}

/// One call to a drawing tool, by an agent through MCP (`via` = `mcp`) or by
/// the assistant inside the editor (`assistant`), and how long it took.
pub fn tool_call(tool: &str, outcome: crate::Outcome, took: std::time::Duration, via: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let tool = label(tool);
        send::counter("tool.call", 1)
            .attribute("tool", tool.clone())
            .attribute("outcome", outcome_name(outcome))
            .attribute("via", label(via))
            .capture();
        send::distribution("tool.duration", took.as_secs_f64() * 1000.0)
            .unit(send::Unit::Millisecond)
            .attribute("tool", tool)
            .attribute("via", label(via))
            .capture();
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (tool, outcome, took, via);
}

/// A menu item was chosen. `item` is its label in Portuguese, the language
/// the program is written in, so the same item counts as one whatever
/// language the window speaks.
pub fn menu(item: &'static str) {
    #[cfg(not(target_arch = "wasm32"))]
    send::counter("editor.menu", 1)
        .attribute("item", label(item))
        .capture();
    #[cfg(target_arch = "wasm32")]
    let _ = item;
}

/// What the request for support led to: `shown`, then `coffee`, `github` or
/// `dismiss`.
pub fn support(action: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    send::counter("support.prompt", 1)
        .attribute("action", label(action))
        .capture();
    #[cfg(target_arch = "wasm32")]
    let _ = action;
}

/// One assistant session, in numbers: how it ended, how long it was, what it
/// read and wrote, and what it cost.
#[cfg(not(target_arch = "wasm32"))]
pub fn assistant_session(s: &crate::analytics::AssistantSession) {
    let model = if s.model_known {
        label(&s.model)
    } else {
        crate::agent::CUSTOM_MODEL.to_owned()
    };
    send::counter("assistant.session", 1)
        .attribute("mode", s.mode)
        .attribute("provider", s.provider)
        .attribute("model", model.clone())
        .attribute("result", s.result)
        .attribute("undone", s.undone)
        .capture();
    send::distribution("assistant.steps", f64::from(s.steps))
        .attribute("mode", s.mode)
        .attribute("result", s.result)
        .capture();
    // A cost of zero is a fact only for a model on the person's machine; for
    // any other, it is a price this build does not know, and counting it
    // would pull the typical cost down.
    if s.mode == "local" || (s.cost_known && s.cost_micro > 0) {
        // A model on the person's machine costs nothing, even one named like
        // a model the price table knows.
        #[allow(clippy::cast_precision_loss)]
        let usd = if s.mode == "local" {
            0.0
        } else {
            s.cost_micro as f64 / 1_000_000.0
        };
        send::distribution("assistant.cost", usd)
            .unit(send::Unit::Other("usd".into()))
            .attribute("mode", s.mode)
            .attribute("provider", s.provider)
            .attribute("model", model.clone())
            .capture();
    }
    for (kind, tokens) in [
        ("input", s.input_tokens),
        ("cache_read", s.cache_read_tokens),
        ("cache_write", s.cache_write_tokens),
        ("output", s.output_tokens),
    ] {
        #[allow(clippy::cast_precision_loss)]
        send::distribution("assistant.tokens", tokens as f64)
            .attribute("kind", kind)
            .attribute("mode", s.mode)
            .attribute("model", model.clone())
            .capture();
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use sentry::protocol::{EnvelopeItem, ItemContainer, LogAttribute, Metric};

    fn metrics(f: impl FnOnce()) -> Vec<Metric> {
        sentry::test::with_captured_envelopes(f)
            .into_iter()
            .flat_map(|envelope| envelope.into_items().collect::<Vec<_>>())
            .flat_map(|item| match item {
                EnvelopeItem::ItemContainer(ItemContainer::Metrics(metrics)) => metrics,
                _ => Vec::new(),
            })
            .collect()
    }

    fn attribute(metric: &Metric, key: &str) -> Option<String> {
        metric
            .attributes
            .get(key)
            .map(|LogAttribute(value)| match value {
                sentry::protocol::Value::String(s) => s.clone(),
                other => other.to_string(),
            })
    }

    /// The labels a metric may carry: the fixed ones of this module and those
    /// Sentry adds itself. Anything else would be a leak.
    fn only_known_labels(metric: &Metric) {
        for key in metric.attributes.keys() {
            assert!(
                key.starts_with("sentry.")
                    || [
                        "mode", "os", "arch", "tool", "outcome", "via", "item", "action",
                        "provider", "model", "result", "undone", "kind"
                    ]
                    .contains(&key.as_ref()),
                "{} carries an unexpected label {key}",
                metric.name
            );
        }
    }

    #[test]
    fn a_tool_call_is_a_count_and_a_duration() {
        let sent = metrics(|| {
            super::tool_call(
                "place",
                crate::Outcome::Refused,
                std::time::Duration::from_millis(12),
                "mcp",
            );
        });
        let count = sent.iter().find(|m| m.name == "tool.call").expect("count");
        assert_eq!(count.value, 1.0);
        assert_eq!(attribute(count, "tool").as_deref(), Some("place"));
        assert_eq!(attribute(count, "outcome").as_deref(), Some("refused"));
        assert_eq!(attribute(count, "via").as_deref(), Some("mcp"));
        let time = sent
            .iter()
            .find(|m| m.name == "tool.duration")
            .expect("duration");
        assert!((time.value - 12.0).abs() < 1.0);
        for metric in &sent {
            only_known_labels(metric);
        }
    }

    /// A session is counted with how it ended, and its cost and tokens are
    /// distributions; nothing of the conversation is among the labels.
    #[test]
    fn an_assistant_session_is_numbers_and_labels() {
        let sent = metrics(|| {
            super::assistant_session(&crate::analytics::AssistantSession {
                mode: "byok",
                provider: "anthropic",
                model: "claude-haiku-5-5".into(),
                model_known: true,
                steps: 7,
                cost_known: true,
                input_tokens: 1200,
                cache_read_tokens: 90_000,
                cache_write_tokens: 3000,
                output_tokens: 800,
                cost_micro: 2150,
                result: "done",
                undone: false,
            });
        });
        let names: Vec<&str> = sent.iter().map(|m| m.name.as_ref()).collect();
        assert!(names.contains(&"assistant.session"));
        assert!(names.contains(&"assistant.steps"));
        assert!(names.contains(&"assistant.cost"));
        assert_eq!(
            names.iter().filter(|n| **n == "assistant.tokens").count(),
            4
        );
        let cost = sent.iter().find(|m| m.name == "assistant.cost").unwrap();
        assert!((cost.value - 0.00215).abs() < 1e-9);
        for metric in &sent {
            only_known_labels(metric);
        }
    }

    /// A session with a call whose usage the provider left out has no cost.
    #[test]
    fn an_unknown_usage_leaves_no_cost() {
        let sent = metrics(|| {
            super::assistant_session(&crate::analytics::AssistantSession {
                mode: "byok",
                provider: "anthropic",
                model: "claude-haiku-5-5".into(),
                model_known: true,
                cost_micro: 1000,
                cost_known: false,
                result: "done",
                ..Default::default()
            });
        });
        assert!(sent.iter().all(|m| m.name != "assistant.cost"));
    }

    /// An unknown price is not a cost of zero.
    #[test]
    fn an_unpriced_session_has_no_cost() {
        let sent = metrics(|| {
            super::assistant_session(&crate::analytics::AssistantSession {
                mode: "byok",
                provider: "openrouter",
                model: "some/model".into(),
                result: "done",
                ..Default::default()
            });
        });
        assert!(sent.iter().all(|m| m.name != "assistant.cost"));
    }

    /// A model name the person typed is theirs: it goes as `custom`, and a
    /// local model costs nothing whatever it is called.
    #[test]
    fn a_typed_model_is_custom_and_local_is_free() {
        let sent = metrics(|| {
            super::assistant_session(&crate::analytics::AssistantSession {
                mode: "local",
                provider: "ollama",
                model: "acme-private-project".into(),
                model_known: false,
                cost_micro: 999,
                result: "done",
                ..Default::default()
            });
        });
        for metric in &sent {
            assert_ne!(
                attribute(metric, "model").as_deref(),
                Some("acme-private-project")
            );
        }
        let session = sent.iter().find(|m| m.name == "assistant.session").unwrap();
        assert_eq!(attribute(session, "model").as_deref(), Some("custom"));
        let cost = sent.iter().find(|m| m.name == "assistant.cost").unwrap();
        assert!(cost.value.abs() < f64::EPSILON);
    }

    #[test]
    fn a_label_is_cut() {
        assert_eq!(super::label(&"x".repeat(200)).chars().count(), 64);
    }

    #[test]
    fn menus_and_support_are_counted() {
        let sent = metrics(|| {
            super::menu("Lista de corte…");
            super::support("coffee");
            super::app_opened("gui");
        });
        let menu = sent.iter().find(|m| m.name == "editor.menu").unwrap();
        assert_eq!(attribute(menu, "item").as_deref(), Some("Lista de corte…"));
        let support = sent.iter().find(|m| m.name == "support.prompt").unwrap();
        assert_eq!(attribute(support, "action").as_deref(), Some("coffee"));
        assert!(sent.iter().any(|m| m.name == "app.open"));
    }
}
