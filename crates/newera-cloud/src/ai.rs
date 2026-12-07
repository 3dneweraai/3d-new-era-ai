//! `/ai/v1/messages`: the editor's assistant paid for with the project's
//! credits (stage 2 of the built-in AI plan).
//!
//! The same format as Anthropic's Messages API, so the `NewEraHosted`
//! provider in `newera-agent` is just another address. Every call goes through
//! these gates, in this order, and each one is an invariant against losing
//! money:
//!
//! 1. the hosted assistant is on (I6, `AI_HOSTED_ENABLED`, off by default);
//! 2. the account is real (an OAuth token from this service) and has not gone
//!    past its calls per minute (I5);
//! 3. the request only uses what the price table knows how to charge: a model
//!    with a price (I9), `max_tokens` within the cap (I5), no feature priced
//!    on its own;
//! 4. in one transaction: the balance covers the price of the call's worst
//!    case in credits, and its worst real cost fits the daily and monthly caps
//!    for everyone (I1, I3); only then is that price reserved;
//! 5. the call goes out with the key of the project's own workspace (I4, the
//!    spending limit set in the Console itself);
//! 6. the whole reservation comes back and the price of the real cost is
//!    debited (`prices::ai_milli`); a failure gives the reservation back with
//!    no debit.
//!
//! The books are `credits.rs`: milli-credits, insert only, the balance their
//! sum.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::credits::{self, Caps, Charge, Hold, Refusal};
use crate::{AppState, oauth, prices, secret};

/// Fields a request may carry. Any other could switch on something priced
/// outside the table (fast mode, a fallback to another model…), and is
/// refused.
const ALLOWED: [&str; 12] = [
    "model",
    "max_tokens",
    "system",
    "tools",
    "messages",
    "output_config",
    "cache_control",
    "tool_choice",
    "thinking",
    "metadata",
    "stop_sequences",
    // Context editing clears old tool results: it has no price of its own and
    // only ever sends less.
    "context_management",
];

/// When a settlement fails (the database away for a moment), it is tried
/// again after these many seconds, all within `credits::STALE_MINUTES`.
const SETTLE_RETRIES: [u64; 6] = [5, 15, 30, 60, 120, 240];

/// A refusal, in the Messages API's error format.
fn refuse(status: StatusCode, kind: &str, message: &str) -> Response {
    (
        status,
        axum::Json(json!({"type": "error", "error": {"type": kind, "message": message}})),
    )
        .into_response()
}

/// What the call used, according to the provider.
#[derive(Debug, Clone)]
pub struct Used {
    pub message_id: String,
    pub model: String,
    pub usage: newera_agent::Usage,
    pub cost_micro: u64,
}

impl Used {
    /// The call as the books charge it: its price by the table, and what it
    /// was.
    #[must_use]
    pub fn charge(&self) -> Charge {
        Charge {
            item: "ai",
            detail: json!({
                "model": self.model,
                "message": self.message_id,
                "input": self.usage.input,
                "cache_read": self.usage.cache_read,
                "cache_write": self.usage.cache_write,
                "output": self.usage.output,
            }),
            cost_micro: self.cost_micro,
            milli: prices::ai_milli(self.cost_micro),
        }
    }
}

/// Settles a call that came back with its usage, and keeps trying in the
/// background when the database fails: a call the provider charged is never
/// left for the sweep to give back as if it had not happened. If every try
/// fails, the usage goes to the error log for the reconciliation.
async fn settle_durably(db: &PgPool, hold: Hold, used: Used) {
    let charge = used.charge();
    let Err(first) = credits::settle(db, &hold, &charge).await else {
        return;
    };
    tracing::warn!(
        "ai: settling {} failed, trying again: {first}",
        hold.reference
    );
    let db = db.clone();
    tokio::spawn(async move {
        for wait in SETTLE_RETRIES {
            tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
            match credits::settle(&db, &hold, &charge).await {
                Ok(()) => return,
                Err(err) => tracing::warn!("ai: settling {} failed again: {err}", hold.reference),
            }
        }
        tracing::error!(
            call = hold.reference,
            account = hold.account_id,
            cost = used.cost_micro,
            model = used.model,
            message = used.message_id,
            "ai: a charged call could not be settled; the reconciliation will show it"
        );
    });
}

/// Checks the request against the price table and the limits. Answers the
/// model's price and `max_tokens`, or the refusal.
fn check_request(
    request: &Value,
    prices: &newera_agent::Prices,
    max_tokens_cap: u32,
) -> Result<(newera_agent::pricing::ModelPrice, u32, bool), String> {
    let fields = request
        .as_object()
        .ok_or("the request is not a JSON object")?;
    if let Some(extra) = fields.keys().find(|k| !ALLOWED.contains(&k.as_str())) {
        return Err(format!("field not accepted here: {extra}"));
    }
    let model = fields
        .get("model")
        .and_then(Value::as_str)
        .ok_or("model is missing")?;
    let price = *prices.check(model)?;
    let max_tokens = fields
        .get("max_tokens")
        .and_then(Value::as_u64)
        .and_then(|m| u32::try_from(m).ok())
        .ok_or("max_tokens is missing")?;
    if max_tokens > max_tokens_cap {
        return Err(format!("max_tokens is above {max_tokens_cap}"));
    }
    // Server tools with a price of their own (web search, code execution) are
    // not in the table; tool search has no separate price, but it runs the
    // model several times in one request.
    let mut server_loop = false;
    if let Some(tools) = fields.get("tools").and_then(Value::as_array) {
        for tool in tools {
            if let Some(kind) = tool.get("type").and_then(Value::as_str)
                && kind != "custom"
            {
                if !kind.starts_with("tool_search_tool_") {
                    return Err(format!("server tool not accepted here: {kind}"));
                }
                server_loop = true;
            }
        }
    }
    // An image or a document fetched by the provider from a URL or a file id
    // weighs what it weighs, not what the body says: its cost has no bound to
    // reserve. Inline (base64) it is in the body, and counted.
    if let Some(messages) = fields.get("messages")
        && let Some(kind) = fetched_media(messages)
    {
        return Err(format!(
            "media by {kind} is not accepted here: send it inline (base64)"
        ));
    }
    Ok((price, max_tokens, server_loop))
}

/// The kind of source (`url`, `file`…) of the first image or document the
/// provider would fetch itself, if any.
fn fetched_media(value: &Value) -> Option<String> {
    match value {
        Value::Object(fields) => {
            if let Some(kind) = fields
                .get("source")
                .and_then(|s| s.get("type"))
                .and_then(Value::as_str)
                && !matches!(kind, "base64" | "text" | "content")
            {
                return Some(kind.to_owned());
            }
            fields.values().find_map(fetched_media)
        }
        Value::Array(items) => items.iter().find_map(fetched_media),
        _ => None,
    }
}

/// Prompt tokens, from above: the body's bytes divided by 3. Text and JSON
/// come to about 4 bytes per token; dividing by 3 leaves room for the
/// reservation never to fall below the real cost.
fn prompt_estimate(body: &[u8]) -> u64 {
    (body.len() as u64).div_ceil(3)
}

/// `POST /ai/v1/messages`.
pub async fn messages(State(app): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    let ai = &app.config.ai;
    // I6: switched off, nobody gets past here, and bring-your-own-key keeps
    // working.
    if !ai.on() {
        return refuse(
            StatusCode::SERVICE_UNAVAILABLE,
            "hosted_disabled",
            "3D New Era credits are not available right now; use your own key",
        );
    }
    let Some(account) = oauth::bearer(&app, &headers).await else {
        return refuse(
            StatusCode::UNAUTHORIZED,
            "authentication_error",
            "sign in with your account",
        );
    };
    if !app.limits.allow(
        &format!("ai:{}", account.id),
        ai.calls_per_minute,
        std::time::Duration::from_mins(1),
    ) {
        return refuse(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limit_error",
            "slow down: too many calls per minute",
        );
    }
    let Ok(request) = serde_json::from_slice::<Value>(&body) else {
        return refuse(
            StatusCode::BAD_REQUEST,
            "invalid_request_error",
            "the body is not JSON",
        );
    };
    let prices = newera_agent::Prices::embedded();
    let (price, max_tokens, server_loop) = match check_request(&request, &prices, ai.max_tokens) {
        Ok(checked) => checked,
        Err(why) => return refuse(StatusCode::BAD_REQUEST, "invalid_request_error", &why),
    };
    // With tool search the server runs the model up to its loop's limit in
    // one request, each run reading the prompt and writing up to max_tokens.
    let runs = if server_loop {
        newera_agent::session::SERVER_LOOP_RUNS
    } else {
        1
    };
    let worst = price
        .worst_case_micro(prompt_estimate(&body), max_tokens)
        .saturating_mul(runs);
    let call = secret::id();
    if let Err(err) = credits::release_stale(&app.db).await {
        tracing::warn!("ai: stale reservations: {err}");
    }
    let caps = Caps {
        daily_micro: ai.daily_cap_micro,
        monthly_micro: ai.monthly_cap_micro,
    };
    let hold = match credits::reserve(
        &app.db,
        &account.id,
        prices::ai_milli(worst),
        worst,
        &call,
        caps,
    )
    .await
    {
        Err(err) => {
            tracing::error!("ai: reservation failed: {err}");
            return refuse(StatusCode::SERVICE_UNAVAILABLE, "api_error", "try again");
        }
        Ok(Err(Refusal::Balance)) => {
            return refuse(
                StatusCode::PAYMENT_REQUIRED,
                "insufficient_credits",
                "the balance does not cover this call",
            );
        }
        // I3: the global cap holds for everyone; until the day turns, only
        // the person's own key works.
        Ok(Err(Refusal::DailyCap | Refusal::MonthlyCap)) => {
            return refuse(
                StatusCode::SERVICE_UNAVAILABLE,
                "hosted_cap",
                "the assistant on credits reached its limit for today; use your own key",
            );
        }
        Ok(Ok(hold)) => hold,
    };

    let key = ai.anthropic_key.clone().unwrap_or_default();
    let mut call_out = app
        .ai_http
        .post(format!("{}/v1/messages", ai.anthropic_url))
        .header("x-api-key", key)
        .header("anthropic-version", newera_agent::anthropic::API_VERSION)
        .header(header::CONTENT_TYPE, "application/json");
    if request.get("context_management").is_some() {
        call_out = call_out.header("anthropic-beta", newera_agent::anthropic::CONTEXT_BETA);
    }
    let sent = call_out.body(body).send().await;
    let (status, text) = match sent {
        Ok(answer) => {
            let status = answer.status();
            (status, answer.text().await.unwrap_or_default())
        }
        Err(err) => {
            tracing::warn!("ai: Anthropic did not answer: {err}");
            if let Err(err) = credits::refund(&app.db, &hold).await {
                tracing::error!("ai: refund failed: {err}");
            }
            return refuse(
                StatusCode::BAD_GATEWAY,
                "api_error",
                "the provider did not answer",
            );
        }
    };
    let reply = (status == StatusCode::OK)
        .then(|| serde_json::from_str::<Value>(&text).ok())
        .flatten()
        .and_then(|v| newera_agent::anthropic::parse_reply(&v).ok());
    match reply {
        Some(reply) => {
            let used = Used {
                cost_micro: price.cost_micro(&reply.usage),
                message_id: reply.id,
                model: reply.model,
                usage: reply.usage,
            };
            settle_durably(&app.db, hold, used).await;
        }
        // With no readable answer there is no usage to charge: the whole
        // reservation goes back.
        None => {
            if let Err(err) = credits::refund(&app.db, &hold).await {
                tracing::error!("ai: closing call {call} failed: {err}");
            }
        }
    }
    (
        StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::BAD_GATEWAY),
        [(header::CONTENT_TYPE, "application/json")],
        text,
    )
        .into_response()
}

/// `GET /ai/v1/balance`: the account's credits, for the panel.
pub async fn balance_of(State(app): State<AppState>, headers: HeaderMap) -> Response {
    let Some(account) = oauth::bearer(&app, &headers).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    match credits::balance(&app.db, &account.id).await {
        Ok(balance) => axum::Json(json!({
            "credits": prices::shown_credits(balance.total()),
            "milli": balance,
            "enabled": app.config.ai.on(),
        }))
        .into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checked(body: &Value) -> Result<u32, String> {
        check_request(body, &newera_agent::Prices::embedded(), 16_000).map(|(_, m, _)| m)
    }

    /// I9 and I5: only what the table can charge, and what fits the cap, goes
    /// through.
    #[test]
    fn only_what_the_price_table_can_charge_goes_through() {
        let ok = json!({"model": "claude-haiku-5-5", "max_tokens": 1000, "messages": []});
        assert_eq!(checked(&ok), Ok(1000));
        let unknown = json!({"model": "claude-x-9", "max_tokens": 10, "messages": []});
        assert!(checked(&unknown).unwrap_err().contains("prices.json"));
        let big = json!({"model": "claude-haiku-5-5", "max_tokens": 64000, "messages": []});
        assert!(checked(&big).unwrap_err().contains("max_tokens"));
        let fast = json!({"model": "claude-sonnet-5-5", "max_tokens": 10, "speed": "fast"});
        assert!(checked(&fast).unwrap_err().contains("speed"));
        let search = json!({"model": "claude-haiku-5-5", "max_tokens": 10,
            "tools": [{"type": "web_search_20260209", "name": "web_search"}]});
        assert!(checked(&search).unwrap_err().contains("web_search"));
        let deferred = json!({"model": "claude-haiku-5-5", "max_tokens": 10,
            "tools": [{"type": "tool_search_tool_bm25_20251119", "name": "tool_search_tool_bm25"},
                      {"name": "home", "input_schema": {"type": "object"}, "defer_loading": true}]});
        assert!(checked(&deferred).is_ok());
        let (_, _, server_loop) =
            check_request(&deferred, &newera_agent::Prices::embedded(), 16_000).unwrap();
        assert!(server_loop, "tool search reserves for the server's loop");
    }

    /// An image the provider would fetch by URL has no size the body shows,
    /// so no worst case to reserve: refused. Inline, it is counted.
    #[test]
    fn media_fetched_by_the_provider_is_refused() {
        let by_url = json!({"model": "claude-haiku-5-5", "max_tokens": 10, "messages": [
            {"role": "user", "content": [{"type": "image", "source": {"type": "url", "url": "https://x/y.png"}}]}
        ]});
        assert!(checked(&by_url).unwrap_err().contains("url"));
        let by_file = json!({"model": "claude-haiku-5-5", "max_tokens": 10, "messages": [
            {"role": "user", "content": [{"type": "document", "source": {"type": "file", "file_id": "f"}}]}
        ]});
        assert!(checked(&by_file).unwrap_err().contains("file"));
        let inline = json!({"model": "claude-haiku-5-5", "max_tokens": 10, "messages": [
            {"role": "user", "content": [{"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "AAAA"}}]}
        ]});
        assert!(checked(&inline).is_ok());
    }

    /// The prompt estimate stays above the real token count.
    #[test]
    fn the_prompt_estimate_errs_high() {
        assert_eq!(prompt_estimate(&[0; 300]), 100);
        assert_eq!(prompt_estimate(&[0; 1]), 1);
    }
}
