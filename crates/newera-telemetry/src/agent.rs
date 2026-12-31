//! The assistant's sessions as Sentry's AI agent monitoring reads them.
//!
//! One request to the assistant is one trace: an `invoke_agent` span over the
//! whole of it, a `chat` span for each call to the model with the tokens it
//! read and wrote and what it cost, and an `execute_tool` span for each tool
//! it ran on the plan. Sentry's AI Agents dashboard draws them: how long a
//! request takes, where the time goes (the model or the tools), what each
//! model costs, which tools fail.
//!
//! What it holds follows Sentry's `gen_ai` conventions, minus the parts that
//! carry content. No prompt, no system instructions, no answer, no tool
//! arguments and no tool results are ever set (`gen_ai.input.messages`,
//! `gen_ai.output.messages`, `gen_ai.system_instructions`,
//! `gen_ai.tool.call.arguments`, `gen_ai.tool.call.result` are left out on
//! purpose, and a test holds that): what the person asked and what was drawn
//! stay on the machine, as they always have. The conversation id is drawn at
//! random when a chat starts and names nothing else.
//!
//! Like everything in this crate it rides the telemetry switch, and is inert
//! when the build has nowhere to report.

/// What a model is called in telemetry when its name is one the person typed
/// rather than one the build knows: a name like that is theirs.
pub const CUSTOM_MODEL: &str = "custom";

/// The name a tool goes by in telemetry when the model asked for one that
/// does not exist: whatever it made up stays out.
pub const UNKNOWN_TOOL: &str = "unknown";

/// What one request runs on, set when it starts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Labels {
    /// `byok`, `local` or `hosted`: who pays.
    pub mode: &'static str,
    /// The provider whose API answers, as Sentry names it: `anthropic`,
    /// `openai`, `openrouter`, `trustedrouter`, `aiapi-network`, `ollama` (the
    /// hosted assistant is Anthropic's API through the project's service).
    pub provider: &'static str,
    /// The model asked for, or [`CUSTOM_MODEL`] for one the build does not
    /// know.
    pub model: String,
    /// A random id for the chat this request belongs to: follow-ups in the
    /// same chat share it.
    pub conversation: String,
}

/// A fresh conversation id: 128 random bits, tied to nothing (not the time,
/// not the machine).
#[cfg(not(target_arch = "wasm32"))]
pub fn new_conversation() -> String {
    sentry::protocol::TraceId::default().to_string()
}

/// A call's tokens, split the way the provider bills them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
    /// Input read without the cache.
    pub input: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    /// Output, thinking included.
    pub output: u64,
}

/// One call to the model that answered.
#[derive(Debug, Clone)]
pub struct Chat {
    pub started: std::time::SystemTime,
    pub ended: std::time::SystemTime,
    /// The model that actually answered.
    pub model: String,
    pub tokens: Tokens,
    /// What it cost in micro-dollars, when this build knows the price.
    pub cost_micro: Option<u64>,
    /// Why the model stopped: `end_turn`, `tool_use`, `max_tokens`…
    pub finish_reason: String,
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use std::time::{Instant, SystemTime};

    use sentry::protocol::{SpanStatus, Value};
    use sentry::{TransactionContext, TransactionOrSpan};

    use super::{Chat, Labels, Tokens};

    /// The agent's name in Sentry.
    const AGENT: &str = "assistant";

    /// One request to the assistant, being traced.
    pub struct AgentRun {
        transaction: sentry::Transaction,
        labels: Labels,
        tool: Option<(String, sentry::Span, Instant)>,
        totals: Tokens,
        cost_micro: u64,
        priced: bool,
    }

    impl std::fmt::Debug for AgentRun {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("AgentRun").finish_non_exhaustive()
        }
    }

    fn text(value: impl Into<String>) -> Value {
        Value::String(value.into())
    }

    /// What every span of a request says about where it ran.
    fn common(span: &TransactionOrSpan, labels: &Labels, operation: &str) {
        span.set_data("gen_ai.operation.name", text(operation));
        span.set_data("gen_ai.provider.name", text(labels.provider));
        span.set_data("gen_ai.request.model", text(labels.model.clone()));
        span.set_data("gen_ai.agent.name", text(AGENT));
        span.set_data("gen_ai.conversation.id", text(labels.conversation.clone()));
        span.set_data("newera.mode", text(labels.mode));
    }

    /// The token counts as Sentry reads them: input with the cache in it,
    /// and the cache parts as subsets of it, never added twice.
    fn usage(span: &TransactionOrSpan, t: Tokens) {
        let input = t.input + t.cache_read + t.cache_write;
        span.set_data("gen_ai.usage.input_tokens", Value::from(input));
        span.set_data(
            "gen_ai.usage.cache_read.input_tokens",
            Value::from(t.cache_read),
        );
        span.set_data(
            "gen_ai.usage.cache_creation.input_tokens",
            Value::from(t.cache_write),
        );
        span.set_data("gen_ai.usage.output_tokens", Value::from(t.output));
        span.set_data("gen_ai.usage.total_tokens", Value::from(input + t.output));
    }

    /// A cost in micro-dollars as the USD Sentry reads, so it keeps ours (the
    /// price table this build carries, which knows the hosted assistant's
    /// models) instead of estimating its own.
    fn cost(span: &TransactionOrSpan, micro: u64) {
        #[allow(clippy::cast_precision_loss)]
        span.set_data(
            "gen_ai.cost.total_tokens",
            Value::from(micro as f64 / 1_000_000.0),
        );
    }

    impl AgentRun {
        /// Starts tracing one request.
        pub fn start(labels: Labels) -> Self {
            let context =
                TransactionContext::new(&format!("invoke_agent {AGENT}"), "gen_ai.invoke_agent");
            let transaction = sentry::start_transaction(context);
            transaction.set_tag("newera.mode", labels.mode);
            common(&transaction.clone().into(), &labels, "invoke_agent");
            Self {
                transaction,
                labels,
                tool: None,
                totals: Tokens::default(),
                cost_micro: 0,
                priced: true,
            }
        }

        /// A call to the model that answered.
        pub fn chat(&mut self, chat: &Chat) {
            let parent: TransactionOrSpan = self.transaction.clone().into();
            let span: TransactionOrSpan = parent
                .start_child_with_details(
                    "gen_ai.chat",
                    &format!("chat {}", self.labels.model),
                    sentry::protocol::SpanId::default(),
                    chat.started,
                )
                .into();
            common(&span, &self.labels, "chat");
            // A model typed by the person answers under the name it was given:
            // that stays out with it.
            let answered = if self.labels.model == super::CUSTOM_MODEL {
                super::CUSTOM_MODEL.to_owned()
            } else {
                chat.model.clone()
            };
            span.set_data("gen_ai.response.model", text(answered));
            span.set_data(
                "gen_ai.response.finish_reasons",
                Value::Array(vec![text(chat.finish_reason.clone())]),
            );
            usage(&span, chat.tokens);
            match chat.cost_micro {
                Some(micro) => {
                    cost(&span, micro);
                    self.cost_micro += micro;
                }
                None => self.priced = false,
            }
            span.set_status(SpanStatus::Ok);
            span.finish_with_timestamp(chat.ended);
            let t = &mut self.totals;
            t.input += chat.tokens.input;
            t.cache_read += chat.tokens.cache_read;
            t.cache_write += chat.tokens.cache_write;
            t.output += chat.tokens.output;
        }

        /// A call to the model that got no answer: `kind` says how it failed
        /// (`transport`, `busy`, `auth`…), never the provider's words.
        /// `maybe_billed` when the request went out and the answer got lost:
        /// the provider may have charged, so the request's total cost is no
        /// longer known.
        pub fn chat_failed(&mut self, started: SystemTime, kind: &str, maybe_billed: bool) {
            if maybe_billed {
                self.priced = false;
            }
            let parent: TransactionOrSpan = self.transaction.clone().into();
            let span: TransactionOrSpan = parent
                .start_child_with_details(
                    "gen_ai.chat",
                    &format!("chat {}", self.labels.model),
                    sentry::protocol::SpanId::default(),
                    started,
                )
                .into();
            common(&span, &self.labels, "chat");
            span.set_data("error.type", text(kind));
            span.set_status(SpanStatus::InternalError);
            span.finish();
        }

        /// The model asked for a tool, which starts now.
        pub fn tool_started(&mut self, name: &str) {
            self.end_tool(false);
            let span = self
                .transaction
                .start_child("gen_ai.execute_tool", &format!("execute_tool {name}"));
            let as_span: TransactionOrSpan = span.clone().into();
            common(&as_span, &self.labels, "execute_tool");
            as_span.set_data("gen_ai.tool.name", text(name));
            as_span.set_data("gen_ai.tool.type", text("function"));
            self.tool = Some((name.to_owned(), span, Instant::now()));
        }

        /// The tool that was running answered: `ok` unless it said it
        /// failed.
        pub fn tool_finished(&mut self, ok: bool) {
            self.end_tool(ok);
        }

        fn end_tool(&mut self, ok: bool) {
            if let Some((name, span, since)) = self.tool.take() {
                if ok {
                    span.set_status(SpanStatus::Ok);
                } else {
                    span.set_data("error.type", text("tool_error"));
                    span.set_status(SpanStatus::InternalError);
                }
                span.finish();
                crate::usage::tool_call(
                    &name,
                    if ok {
                        crate::Outcome::Ok
                    } else {
                        crate::Outcome::Failed
                    },
                    since.elapsed(),
                    "assistant",
                );
            }
        }

        /// The request ended, with `result` (`done`, `stopped`, `limit`,
        /// `refused`, `budget` or `error`).
        pub fn finish(mut self, result: &str) {
            self.end_tool(false);
            let root: TransactionOrSpan = self.transaction.clone().into();
            usage(&root, self.totals);
            if self.priced {
                cost(&root, self.cost_micro);
            }
            root.set_data("newera.result", text(result));
            self.transaction.set_tag("newera.result", result);
            self.transaction.set_status(match result {
                "done" => SpanStatus::Ok,
                "stopped" => SpanStatus::Cancelled,
                "limit" | "budget" => SpanStatus::ResourceExhausted,
                "refused" => SpanStatus::PermissionDenied,
                _ => SpanStatus::InternalError,
            });
            self.transaction.finish();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use imp::AgentRun;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use std::time::{Duration, SystemTime};

    use sentry::protocol::{EnvelopeItem, Value};

    use super::*;

    fn labels() -> Labels {
        Labels {
            mode: "byok",
            provider: "anthropic",
            model: "claude-haiku-5-5".into(),
            conversation: "c0ffee".into(),
        }
    }

    fn traced(f: impl FnOnce()) -> Vec<sentry::protocol::Transaction<'static>> {
        let options = sentry::ClientOptions::default().traces_sample_rate(1.0);
        sentry::test::with_captured_envelopes_options(f, options)
            .into_iter()
            .flat_map(|e| e.into_items().collect::<Vec<_>>())
            .filter_map(|item| match item {
                EnvelopeItem::Transaction(t) => Some(*t),
                _ => None,
            })
            .collect()
    }

    fn one_request() {
        let mut run = AgentRun::start(labels());
        let start = SystemTime::now();
        run.chat(&Chat {
            started: start,
            ended: start + Duration::from_millis(900),
            model: "claude-haiku-5-5-20261001".into(),
            tokens: Tokens {
                input: 100,
                cache_read: 9000,
                cache_write: 300,
                output: 80,
            },
            cost_micro: Some(1500),
            finish_reason: "tool_use".into(),
        });
        run.tool_started("place");
        run.tool_finished(true);
        run.tool_started("measure");
        run.tool_finished(false);
        run.chat_failed(SystemTime::now(), "transport", false);
        run.finish("error");
    }

    /// One request is one trace, with the spans Sentry's agent dashboard
    /// reads and the tokens counted once.
    #[test]
    fn a_request_is_an_agent_trace() {
        let sent = traced(one_request);
        assert_eq!(sent.len(), 1, "one transaction per request");
        let t = &sent[0];
        let root = t.contexts.get("trace").expect("trace context");
        let sentry::protocol::Context::Trace(root) = root else {
            panic!("a trace context")
        };
        assert_eq!(root.op.as_deref(), Some("gen_ai.invoke_agent"));
        assert_eq!(
            root.data.get("gen_ai.usage.input_tokens"),
            Some(&Value::from(9400_u64))
        );
        assert_eq!(
            root.data.get("gen_ai.usage.total_tokens"),
            Some(&Value::from(9480_u64))
        );
        let ops: Vec<&str> = t.spans.iter().filter_map(|s| s.op.as_deref()).collect();
        assert_eq!(
            ops.iter().filter(|o| **o == "gen_ai.chat").count(),
            2,
            "{ops:?}"
        );
        assert_eq!(
            ops.iter().filter(|o| **o == "gen_ai.execute_tool").count(),
            2
        );
        let chat = t
            .spans
            .iter()
            .find(|s| s.op.as_deref() == Some("gen_ai.chat"))
            .unwrap();
        assert_eq!(
            chat.data.get("gen_ai.response.model"),
            Some(&Value::from("claude-haiku-5-5-20261001"))
        );
        assert_eq!(
            chat.data.get("gen_ai.cost.total_tokens"),
            Some(&Value::from(0.0015))
        );
    }

    /// A call that may have been billed with its answer lost leaves the
    /// request's total cost unknown rather than too low.
    #[test]
    fn a_lost_answer_leaves_the_cost_unknown() {
        let sent = traced(|| {
            let mut run = AgentRun::start(labels());
            run.chat_failed(SystemTime::now(), "interrupted", true);
            run.finish("error");
        });
        let sentry::protocol::Context::Trace(root) = &sent[0].contexts["trace"] else {
            panic!()
        };
        assert!(!root.data.contains_key("gen_ai.cost.total_tokens"));
    }

    /// Nothing of what was asked, answered or drawn is in the trace: the
    /// `gen_ai` attributes that carry content are never set.
    #[test]
    fn no_content_leaves() {
        let sent = traced(one_request);
        let forbidden = [
            "gen_ai.input.messages",
            "gen_ai.output.messages",
            "gen_ai.system_instructions",
            "gen_ai.tool.call.arguments",
            "gen_ai.tool.call.result",
            "gen_ai.tool.definitions",
            "gen_ai.prompt",
            "gen_ai.request.messages",
            "gen_ai.response.text",
        ];
        for t in &sent {
            let sentry::protocol::Context::Trace(root) = &t.contexts["trace"] else {
                panic!()
            };
            let keys = root
                .data
                .keys()
                .chain(t.spans.iter().flat_map(|s| s.data.keys()));
            for key in keys {
                assert!(!forbidden.contains(&key.as_str()), "{key} leaves");
                assert!(
                    key.starts_with("gen_ai.")
                        || key.starts_with("newera.")
                        || key == "error.type"
                        || key.starts_with("thread.")
                        || key.starts_with("sentry."),
                    "unexpected attribute {key}"
                );
            }
        }
    }

    #[test]
    fn conversations_are_random() {
        let ids: Vec<String> = (0..8).map(|_| new_conversation()).collect();
        let mut unique = ids.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), ids.len());
        // No shared tail: nothing of the process or the time rides along.
        assert!(ids.windows(2).any(|w| w[0][24..] != w[1][24..]));
    }
}
