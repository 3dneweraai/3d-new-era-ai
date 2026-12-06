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
//! 4. in one transaction: the balance covers the call's worst case, and so do
//!    the daily and monthly caps for everyone (I1, I3); only then is the worst
//!    case reserved in the ledger;
//! 5. the call goes out with the key of the project's own workspace (I4, the
//!    spending limit set in the Console itself);
//! 6. the whole reservation comes back and the real cost is debited; a failure
//!    gives the reservation back with no debit.
//!
//! The ledger only takes inserts, in micro-dollars (A11). The balance is its
//! sum.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::{AppState, oauth, secret};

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

/// A reservation open for longer than this belongs to a call that died half
/// way (the service restarted): it goes back to the account. Longer than a
/// call can live: the provider's 10 minutes, plus the settlement's retries.
const STALE_MINUTES: i32 = 15;

/// The lock that puts reservations, settlements and the sweep of stale
/// reservations in one line: whoever holds it sees the books as they are.
const BOOKS_LOCK: i64 = 7_006_007;

/// When a settlement fails (the database away for a moment), it is tried
/// again after these many seconds, all within [`STALE_MINUTES`].
const SETTLE_RETRIES: [u64; 6] = [5, 15, 30, 60, 120, 240];

/// A refusal, in the Messages API's error format.
fn refuse(status: StatusCode, kind: &str, message: &str) -> Response {
    (
        status,
        axum::Json(json!({"type": "error", "error": {"type": kind, "message": message}})),
    )
        .into_response()
}

/// Why a reservation could not be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The account's balance does not cover the worst case (I1).
    Balance,
    /// The day's spending, open reservations included, would pass the cap (I3).
    DailyCap,
    /// The month's would too (I3).
    MonthlyCap,
}

/// The caps that hold for every account together.
#[derive(Debug, Clone, Copy)]
pub struct Caps {
    pub daily_micro: u64,
    pub monthly_micro: u64,
}

fn micro(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

/// The account's balance: the sum of its ledger.
pub async fn balance(db: &PgPool, account_id: &str) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "select coalesce(sum(delta_micro), 0)::bigint from credit_ledger where account_id = $1",
    )
    .bind(account_id)
    .fetch_one(db)
    .await
}

/// Gives back the reservations that have been open for too long. It holds
/// the books' lock, so a settlement sees either the reservation still open or
/// already given back, never both (see [`settle`]).
pub async fn release_stale(db: &PgPool) -> sqlx::Result<u64> {
    let mut tx = db.begin().await?;
    lock_books(&mut tx).await?;
    let done = sqlx::query(
        "insert into credit_ledger (account_id, delta_micro, kind, ref)
         select r.account_id, -r.delta_micro, 'refund', r.ref from credit_ledger r
         where r.kind = 'reserve'
           and r.created_at < now() - make_interval(mins => $1)
           and not exists (select 1 from credit_ledger f where f.kind = 'refund' and f.ref = r.ref)
         on conflict (ref) where kind = 'refund' do nothing",
    )
    .bind(STALE_MINUTES)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(done.rows_affected())
}

/// Takes the books' lock for the transaction, waiting 10 seconds at most: a
/// call never waits long enough in line for its reservation to look stale.
async fn lock_books(tx: &mut sqlx::PgConnection) -> sqlx::Result<()> {
    sqlx::query("set local lock_timeout = '10s'")
        .execute(&mut *tx)
        .await?;
    sqlx::query("select pg_advisory_xact_lock($1)")
        .bind(BOOKS_LOCK)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

/// What the provider cost in a period (the `settle` debits) plus the worst
/// case of everything in flight: what the global caps compare against.
async fn committed(tx: &mut sqlx::PgConnection, period: Period) -> sqlx::Result<i64> {
    let query = match period {
        Period::Day => {
            "select (
                coalesce((select -sum(delta_micro) from credit_ledger
                          where kind = 'settle' and created_at >= date_trunc('day', now())), 0)
              + coalesce((select -sum(delta_micro) from credit_ledger where kind = 'reserve'), 0)
              - coalesce((select sum(delta_micro) from credit_ledger where kind = 'refund'), 0)
            )::bigint"
        }
        Period::Month => {
            "select (
                coalesce((select -sum(delta_micro) from credit_ledger
                          where kind = 'settle' and created_at >= date_trunc('month', now())), 0)
              + coalesce((select -sum(delta_micro) from credit_ledger where kind = 'reserve'), 0)
              - coalesce((select sum(delta_micro) from credit_ledger where kind = 'refund'), 0)
            )::bigint"
        }
    };
    sqlx::query_scalar(query).fetch_one(tx).await
}

#[derive(Debug, Clone, Copy)]
enum Period {
    Day,
    Month,
}

/// Reserves the call's worst case, if the balance and the caps allow it (I1,
/// I3). A global lock serializes reservations: two calls at the same time do
/// not both get through a balance that only covered one.
pub async fn reserve(
    db: &PgPool,
    account_id: &str,
    worst_micro: u64,
    call: &str,
    caps: Caps,
) -> sqlx::Result<Result<(), Refusal>> {
    let mut tx = db.begin().await?;
    lock_books(&mut tx).await?;
    let worst = micro(worst_micro);
    let balance: i64 = sqlx::query_scalar(
        "select coalesce(sum(delta_micro), 0)::bigint from credit_ledger where account_id = $1",
    )
    .bind(account_id)
    .fetch_one(&mut *tx)
    .await?;
    if balance < worst {
        return Ok(Err(Refusal::Balance));
    }
    if committed(&mut tx, Period::Day).await? + worst > micro(caps.daily_micro) {
        return Ok(Err(Refusal::DailyCap));
    }
    if committed(&mut tx, Period::Month).await? + worst > micro(caps.monthly_micro) {
        return Ok(Err(Refusal::MonthlyCap));
    }
    // Stamped when it is written, not when the transaction began: the time
    // spent waiting for the lock does not age the reservation.
    sqlx::query(
        "insert into credit_ledger (account_id, delta_micro, kind, ref, created_at)
         values ($1, $2, 'reserve', $3, clock_timestamp())",
    )
    .bind(account_id)
    .bind(-worst)
    .bind(call)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Ok(()))
}

/// Gives back the reservation of a call that did not happen.
pub async fn refund(
    db: &PgPool,
    account_id: &str,
    worst_micro: u64,
    call: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into credit_ledger (account_id, delta_micro, kind, ref) values ($1, $2, 'refund', $3)
         on conflict (ref) where kind = 'refund' do nothing",
    )
    .bind(account_id)
    .bind(micro(worst_micro))
    .bind(call)
    .execute(db)
    .await?;
    Ok(())
}

/// What the call used, according to the provider.
#[derive(Debug, Clone)]
pub struct Used {
    pub message_id: String,
    pub model: String,
    pub usage: newera_agent::Usage,
    pub cost_micro: u64,
}

/// Closes the call: gives the reservation back, debits the real cost and
/// records the call, in one transaction under the books' lock. The debit
/// never goes past the reservation, so the balance never turns negative
/// (I1); a real cost above it is an alarm.
///
/// If the sweep already gave the reservation back (the call outlived
/// [`STALE_MINUTES`]), those credits may have been spent since: the debit then
/// takes no more than the balance holds, and the rest is left for the
/// reconciliation to flag. Settling twice (a retry after a commit whose
/// answer was lost) changes nothing the second time.
pub async fn settle(
    db: &PgPool,
    account_id: &str,
    worst_micro: u64,
    call: &str,
    used: &Used,
) -> sqlx::Result<()> {
    if used.cost_micro > worst_micro {
        tracing::error!(
            call,
            cost = used.cost_micro,
            reserved = worst_micro,
            "ai: the call cost more than its reservation; debit capped at the reservation"
        );
    }
    let mut charged = used.cost_micro.min(worst_micro);
    let mut tx = db.begin().await?;
    lock_books(&mut tx).await?;
    let settled: bool = sqlx::query_scalar(
        "select exists (select 1 from credit_ledger where kind = 'settle' and ref = $1)",
    )
    .bind(call)
    .fetch_one(&mut *tx)
    .await?;
    if settled {
        return Ok(());
    }
    let released = sqlx::query(
        "insert into credit_ledger (account_id, delta_micro, kind, ref) values ($1, $2, 'refund', $3)
         on conflict (ref) where kind = 'refund' do nothing",
    )
    .bind(account_id)
    .bind(micro(worst_micro))
    .bind(call)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    if !released {
        let balance: i64 = sqlx::query_scalar(
            "select coalesce(sum(delta_micro), 0)::bigint from credit_ledger where account_id = $1",
        )
        .bind(account_id)
        .fetch_one(&mut *tx)
        .await?;
        let room = u64::try_from(balance).unwrap_or(0);
        if charged > room {
            tracing::error!(
                call,
                cost = charged,
                balance,
                "ai: a call outlived its reservation and the balance no longer covers it; debit capped at the balance"
            );
            charged = room;
        }
    }
    sqlx::query(
        "insert into credit_ledger (account_id, delta_micro, kind, ref) values ($1, $2, 'settle', $3)
         on conflict (ref) where kind = 'settle' do nothing",
    )
    .bind(account_id)
    .bind(-micro(charged))
    .bind(call)
    .execute(&mut *tx)
    .await?;
    let tokens = |n: u64| i32::try_from(n).unwrap_or(i32::MAX);
    let id = if used.message_id.is_empty() {
        call.to_owned()
    } else {
        used.message_id.clone()
    };
    sqlx::query(
        "insert into ai_calls (id, account_id, model, input_tokens, cache_read, cache_write, output_tokens, cost_micro)
         values ($1, $2, $3, $4, $5, $6, $7, $8) on conflict (id) do nothing",
    )
    .bind(id)
    .bind(account_id)
    .bind(&used.model)
    .bind(tokens(used.usage.input))
    .bind(tokens(used.usage.cache_read))
    .bind(tokens(used.usage.cache_write))
    .bind(tokens(used.usage.output))
    .bind(micro(used.cost_micro))
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

/// Settles a call that came back with its usage, and keeps trying in the
/// background when the database fails: a call the provider charged is never
/// left for the sweep to give back as if it had not happened. If every try
/// fails, the usage goes to the error log for the reconciliation.
async fn settle_durably(db: &PgPool, account_id: &str, worst_micro: u64, call: &str, used: Used) {
    let Err(first) = settle(db, account_id, worst_micro, call, &used).await else {
        return;
    };
    tracing::warn!("ai: settling {call} failed, trying again: {first}");
    let (db, account_id, call) = (db.clone(), account_id.to_owned(), call.to_owned());
    tokio::spawn(async move {
        for wait in SETTLE_RETRIES {
            tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
            match settle(&db, &account_id, worst_micro, &call, &used).await {
                Ok(()) => return,
                Err(err) => tracing::warn!("ai: settling {call} failed again: {err}"),
            }
        }
        tracing::error!(
            call,
            account = account_id,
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
    if let Err(err) = release_stale(&app.db).await {
        tracing::warn!("ai: stale reservations: {err}");
    }
    let caps = Caps {
        daily_micro: ai.daily_cap_micro,
        monthly_micro: ai.monthly_cap_micro,
    };
    match reserve(&app.db, &account.id, worst, &call, caps).await {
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
        Ok(Ok(())) => {}
    }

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
            if let Err(err) = refund(&app.db, &account.id, worst, &call).await {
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
            settle_durably(&app.db, &account.id, worst, &call, used).await;
        }
        // With no readable answer there is no usage to charge: the whole
        // reservation goes back.
        None => {
            if let Err(err) = refund(&app.db, &account.id, worst, &call).await {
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

/// `GET /ai/v1/balance`: the account's balance, for the panel.
pub async fn balance_of(State(app): State<AppState>, headers: HeaderMap) -> Response {
    let Some(account) = oauth::bearer(&app, &headers).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    match balance(&app.db, &account.id).await {
        Ok(micro) => axum::Json(json!({"balance_micro": micro, "enabled": app.config.ai.on()}))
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
