//! The assistant on credits, end to end, against a real Postgres and a fake
//! Anthropic: every invariant against losing money in the built-in AI plan
//! (I1 to I9) has here the case that would break it.
//!
//! Needs `TEST_DATABASE_URL`, like `flow.rs`; without it, says so and passes.
#![cfg(feature = "hosted-ai")]

use std::sync::{Arc, Mutex};

use newera_cloud::billing::{self, Credited, Payment};
use newera_cloud::config::{Ai, Mail};
use newera_cloud::{AppState, Config, ai, secret};
use serde_json::{Value, json};

/// What the fake Anthropic saw, and what it answers.
#[derive(Debug, Default)]
struct Upstream {
    calls: Vec<(Option<String>, Value)>,
    status: u16,
}

type Seen = Arc<Mutex<Upstream>>;

/// An Anthropic that always answers the same usage: 1000 input tokens and 500
/// output tokens (on Haiku 5.5, 100 + 250 = 350 micro-dollars).
async fn fake_anthropic() -> (String, Seen) {
    use axum::routing::post;
    let seen: Seen = Arc::new(Mutex::new(Upstream {
        status: 200,
        ..Upstream::default()
    }));
    let state = seen.clone();
    let app = axum::Router::new().route(
        "/v1/messages",
        post(move |headers: axum::http::HeaderMap, body: String| {
            let state = state.clone();
            async move {
                let key = headers
                    .get("x-api-key")
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_owned);
                let mut s = state.lock().unwrap();
                s.calls
                    .push((key, serde_json::from_str(&body).unwrap_or(Value::Null)));
                let status = axum::http::StatusCode::from_u16(s.status).unwrap();
                let reply = json!({
                    "id": format!("msg_{}", s.calls.len()),
                    "type": "message",
                    "role": "assistant",
                    "model": "claude-haiku-5-5",
                    "content": [{"type": "text", "text": "ok"}],
                    "stop_reason": "end_turn",
                    "usage": {"input_tokens": 1000, "output_tokens": 500}
                });
                (status, axum::Json(reply))
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (base, seen)
}

/// A fresh database and the service, with the hosted assistant set up by `ai`.
async fn service(ai: Ai) -> Option<(String, AppState)> {
    let Ok(admin) = std::env::var("TEST_DATABASE_URL") else {
        eprintln!("TEST_DATABASE_URL not set: skipping");
        return None;
    };
    let name = format!("newera_test_{}", secret::id());
    let pool = sqlx::PgPool::connect(&admin).await.unwrap();
    sqlx::query(sqlx::AssertSqlSafe(format!("create database {name}")))
        .execute(&pool)
        .await
        .unwrap();
    let url = match admin.rsplit_once('/') {
        Some((server, _)) => format!("{server}/{name}"),
        None => panic!("TEST_DATABASE_URL has no database name"),
    };
    let db = newera_cloud::database(&url).await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let config = Config {
        public_url: base.clone(),
        database_url: url,
        site_origins: vec![],
        mail: Mail::Log,
        google: None,
        editor_url: "http://127.0.0.1/editor/".into(),
        port: 0,
        ai,
    };
    let state = AppState::new(config, db);
    let app = newera_cloud::router(&state);
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    Some((base, state))
}

fn on(upstream: &str) -> Ai {
    Ai {
        enabled: true,
        anthropic_key: Some("sk-project-workspace".into()),
        anthropic_url: upstream.to_owned(),
        ..Ai::default()
    }
}

/// An account with a valid OAuth access token.
async fn account(state: &AppState, email: &str) -> (String, String) {
    let account = newera_cloud::accounts::find_or_create(&state.db, email)
        .await
        .unwrap();
    let token = secret::token();
    sqlx::query(
        "insert into oauth_tokens (token_hash, kind, client_id, account_id, scope, family, expires_at)
         values ($1, 'access', 'test', $2, 'newera', $3, now() + interval '1 hour')",
    )
    .bind(secret::hash(&token))
    .bind(&account.id)
    .bind(secret::id())
    .execute(&state.db)
    .await
    .unwrap();
    (account.id, token)
}

async fn buy(state: &AppState, account_id: &str, reference: &str) -> Credited {
    billing::credit(
        &state.db,
        &Payment {
            reference: reference.into(),
            account_id: account_id.into(),
            package: billing::package("usd10").unwrap(),
            gross_micro: 10_000_000,
            fee_micro: 1_000_000,
        },
    )
    .await
    .unwrap()
}

async fn call(base: &str, token: &str, body: &Value) -> (u16, Value) {
    let answer = reqwest::Client::new()
        .post(format!("{base}/ai/v1/messages"))
        .bearer_auth(token)
        .json(body)
        .send()
        .await
        .unwrap();
    let status = answer.status().as_u16();
    (status, answer.json().await.unwrap_or(Value::Null))
}

fn request(max_tokens: u32) -> Value {
    json!({
        "model": "claude-haiku-5-5",
        "max_tokens": max_tokens,
        "messages": [{"role": "user", "content": "a bedroom"}]
    })
}

async fn kinds(state: &AppState, account_id: &str) -> Vec<(String, i64)> {
    sqlx::query_as("select kind, delta_micro from credit_ledger where account_id = $1 order by id")
        .bind(account_id)
        .fetch_all(&state.db)
        .await
        .unwrap()
}

/// I6: switched off (the default), nothing goes through, even with a balance.
#[tokio::test]
async fn off_by_default_and_nothing_goes_through() {
    let (upstream, seen) = fake_anthropic().await;
    let Some((base, state)) = service(Ai {
        anthropic_url: upstream,
        anthropic_key: Some("sk".into()),
        ..Ai::default()
    })
    .await
    else {
        return;
    };
    let (id, token) = account(&state, "a@example.com").await;
    buy(&state, &id, "pay_1").await;
    let (status, answer) = call(&base, &token, &request(100)).await;
    assert_eq!(status, 503);
    assert_eq!(answer["error"]["type"], "hosted_disabled");
    assert!(seen.lock().unwrap().calls.is_empty());
}

/// I2 and I8: a new account has no credit at all; no purchase, no call.
#[tokio::test]
async fn a_new_account_has_no_free_credit() {
    let (upstream, seen) = fake_anthropic().await;
    let Some((base, state)) = service(on(&upstream)).await else {
        return;
    };
    let (id, token) = account(&state, "new@example.com").await;
    assert_eq!(ai::balance(&state.db, &id).await.unwrap(), 0);
    let (status, answer) = call(&base, &token, &request(100)).await;
    assert_eq!(status, 402, "{answer}");
    assert!(seen.lock().unwrap().calls.is_empty());
    assert!(kinds(&state, &id).await.is_empty(), "nothing reserved");
}

/// I1 and I4: with a balance, the call reserves its worst case before it goes
/// out, goes out with the key of the project's workspace (never the person's
/// token), and at the end the reservation comes back and only the real cost
/// stays debited.
#[tokio::test]
async fn a_call_reserves_first_and_settles_the_real_cost() {
    let (upstream, seen) = fake_anthropic().await;
    let Some((base, state)) = service(on(&upstream)).await else {
        return;
    };
    let (id, token) = account(&state, "paid@example.com").await;
    assert_eq!(buy(&state, &id, "pay_2").await, Credited::Now);
    assert_eq!(
        buy(&state, &id, "pay_2").await,
        Credited::Already,
        "a repeated webhook does not credit again"
    );
    let (status, answer) = call(&base, &token, &request(1000)).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["content"][0]["text"], "ok");
    {
        let seen = seen.lock().unwrap();
        assert_eq!(seen.calls.len(), 1);
        assert_eq!(seen.calls[0].0.as_deref(), Some("sk-project-workspace"));
        assert_eq!(seen.calls[0].1["model"], "claude-haiku-5-5");
    }
    let rows = kinds(&state, &id).await;
    let names: Vec<&str> = rows.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(names, ["purchase", "reserve", "refund", "settle"]);
    assert_eq!(rows[1].1, -rows[2].1, "the whole reservation comes back");
    assert_eq!(rows[3].1, -350, "the real cost, by the table");
    assert_eq!(ai::balance(&state.db, &id).await.unwrap(), 4_500_000 - 350);
    let logged: i64 = sqlx::query_scalar("select count(*) from ai_calls where account_id = $1")
        .bind(&id)
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(logged, 1);
}

/// I1: the balance has to cover the whole worst case, not the likely cost.
#[tokio::test]
async fn the_balance_must_cover_the_worst_case() {
    let (upstream, seen) = fake_anthropic().await;
    let Some((base, state)) = service(on(&upstream)).await else {
        return;
    };
    let (id, token) = account(&state, "little@example.com").await;
    sqlx::query(
        "insert into credit_ledger (account_id, delta_micro, kind) values ($1, 1000, 'grant')",
    )
    .bind(&id)
    .execute(&state.db)
    .await
    .unwrap();
    // 16,000 output tokens on Haiku may cost up to US$ 0.04: more than 1000 µUS$.
    let (status, _) = call(&base, &token, &request(16_000)).await;
    assert_eq!(status, 402);
    assert!(seen.lock().unwrap().calls.is_empty());
    assert!(ai::balance(&state.db, &id).await.unwrap() >= 0);
}

/// A provider failure gives the reservation back with no debit at all.
#[tokio::test]
async fn a_failed_call_costs_nothing() {
    let (upstream, seen) = fake_anthropic().await;
    seen.lock().unwrap().status = 529;
    let Some((base, state)) = service(on(&upstream)).await else {
        return;
    };
    let (id, token) = account(&state, "failure@example.com").await;
    buy(&state, &id, "pay_3").await;
    let (status, _) = call(&base, &token, &request(100)).await;
    assert_eq!(status, 529);
    assert_eq!(ai::balance(&state.db, &id).await.unwrap(), 4_500_000);
}

/// I3: the daily cap holds for every account together, open reservations
/// included.
#[tokio::test]
async fn the_daily_cap_stops_everyone() {
    let (upstream, seen) = fake_anthropic().await;
    let Some((base, state)) = service(Ai {
        daily_cap_micro: 10_000,
        ..on(&upstream)
    })
    .await
    else {
        return;
    };
    let (id, token) = account(&state, "cap@example.com").await;
    buy(&state, &id, "pay_4").await;
    // The worst case of 1000 output tokens (a little over US$ 0.0025) fits; the
    // one of 16,000 does not fit the US$ 0.01 cap.
    assert_eq!(call(&base, &token, &request(1000)).await.0, 200);
    let (status, answer) = call(&base, &token, &request(16_000)).await;
    assert_eq!(status, 503);
    assert_eq!(answer["error"]["type"], "hosted_cap");
    assert_eq!(seen.lock().unwrap().calls.len(), 1);
}

/// I5 and I9: `max_tokens` above the cap, a model with no price, and calls per
/// minute.
#[tokio::test]
async fn limits_per_call_and_per_account() {
    let (upstream, seen) = fake_anthropic().await;
    let Some((base, state)) = service(Ai {
        calls_per_minute: 3,
        ..on(&upstream)
    })
    .await
    else {
        return;
    };
    let (id, token) = account(&state, "limit@example.com").await;
    buy(&state, &id, "pay_5").await;
    assert_eq!(call(&base, &token, &request(64_000)).await.0, 400);
    let mut unknown = request(100);
    unknown["model"] = json!("claude-without-price");
    assert_eq!(call(&base, &token, &unknown).await.0, 400);
    assert_eq!(call(&base, &token, &request(100)).await.0, 200);
    assert_eq!(
        call(&base, &token, &request(100)).await.0,
        429,
        "the fourth in the same minute"
    );
    assert_eq!(seen.lock().unwrap().calls.len(), 1);
    assert_eq!(call(&base, "fake-token", &request(100)).await.0, 401);
}

/// The reservation of a call that died half way goes back to the account.
#[tokio::test]
async fn a_stale_reservation_comes_back() {
    let Some((_, state)) = service(Ai::default()).await else {
        return;
    };
    let (id, _) = account(&state, "stale@example.com").await;
    buy(&state, &id, "pay_6").await;
    sqlx::query(
        "insert into credit_ledger (account_id, delta_micro, kind, ref, created_at)
         values ($1, -1000000, 'reserve', 'dead', now() - interval '1 hour')",
    )
    .bind(&id)
    .execute(&state.db)
    .await
    .unwrap();
    assert_eq!(ai::balance(&state.db, &id).await.unwrap(), 3_500_000);
    assert_eq!(ai::release_stale(&state.db).await.unwrap(), 1);
    assert_eq!(ai::release_stale(&state.db).await.unwrap(), 0, "only once");
    assert_eq!(ai::balance(&state.db, &id).await.unwrap(), 4_500_000);
}

/// I7: the debits and net revenue the reconciliation reads from the database.
#[tokio::test]
async fn the_reconciliation_reads_the_books() {
    let (upstream, _) = fake_anthropic().await;
    let Some((base, state)) = service(on(&upstream)).await else {
        return;
    };
    let (id, token) = account(&state, "books@example.com").await;
    buy(&state, &id, "pay_7").await;
    assert_eq!(call(&base, &token, &request(1000)).await.0, 200);
    let (today, tomorrow): (String, String) =
        sqlx::query_as("select current_date::text, (current_date + 1)::text")
            .fetch_one(&state.db)
            .await
            .unwrap();
    let (debited, revenue) = newera_cloud::reconcile::ledger(&state.db, &today, &tomorrow)
        .await
        .unwrap();
    assert_eq!((debited, revenue), (350, 9_000_000));
}

/// I1: if the provider charges more than the reservation (an answer longer
/// than the `max_tokens` asked for, a wrong price in the table), the debit
/// stops at the reservation and the balance does not turn negative; the rest
/// is an alarm for the reconciliation.
#[tokio::test]
async fn a_call_never_debits_past_its_reservation() {
    let (upstream, _) = fake_anthropic().await;
    let Some((base, state)) = service(on(&upstream)).await else {
        return;
    };
    let (id, token) = account(&state, "overrun@example.com").await;
    buy(&state, &id, "pay_8").await;
    // 100 output tokens reserved; the fake answers 500.
    assert_eq!(call(&base, &token, &request(100)).await.0, 200);
    let rows = kinds(&state, &id).await;
    let reserved = -rows[1].1;
    assert!(reserved < 350, "the reservation is below the reported cost");
    assert_eq!(rows[3], ("settle".to_owned(), -reserved));
    let real: i64 = sqlx::query_scalar("select cost_micro from ai_calls where account_id = $1")
        .bind(&id)
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(
        real, 350,
        "the real cost is recorded for the reconciliation"
    );
}

/// A reservation given back by the sweep and then closed by its call (which
/// took more than 15 minutes) comes back only once: the balance keeps the
/// debit and nothing more.
#[tokio::test]
async fn a_reservation_is_given_back_once() {
    let Some((_, state)) = service(Ai::default()).await else {
        return;
    };
    let (id, _) = account(&state, "twice@example.com").await;
    buy(&state, &id, "pay_9").await;
    sqlx::query(
        "insert into credit_ledger (account_id, delta_micro, kind, ref, created_at)
         values ($1, -1000, 'reserve', 'slow', now() - interval '1 hour')",
    )
    .bind(&id)
    .execute(&state.db)
    .await
    .unwrap();
    assert_eq!(ai::release_stale(&state.db).await.unwrap(), 1);
    let used = ai::Used {
        message_id: "msg_slow".into(),
        model: "claude-haiku-5-5".into(),
        usage: newera_agent::Usage::default(),
        cost_micro: 300,
    };
    ai::settle(&state.db, &id, 1000, "slow", &used)
        .await
        .unwrap();
    ai::refund(&state.db, &id, 1000, "slow").await.unwrap();
    assert_eq!(ai::balance(&state.db, &id).await.unwrap(), 4_500_000 - 300);
}

/// A call that outlived its reservation, whose credits were spent after the
/// sweep gave them back: the debit stops at what the balance holds, so it
/// never turns negative (I1). Settling it again debits nothing more.
#[tokio::test]
async fn a_late_settlement_never_takes_the_balance_below_zero() {
    let Some((_, state)) = service(Ai::default()).await else {
        return;
    };
    let (id, _) = account(&state, "late@example.com").await;
    buy(&state, &id, "pay_10").await;
    sqlx::query(
        "insert into credit_ledger (account_id, delta_micro, kind, ref, created_at)
         values ($1, -1000, 'reserve', 'late', now() - interval '1 hour')",
    )
    .bind(&id)
    .execute(&state.db)
    .await
    .unwrap();
    assert_eq!(ai::release_stale(&state.db).await.unwrap(), 1);
    // The credits given back are spent by other calls: 100 micro-dollars left.
    sqlx::query(
        "insert into credit_ledger (account_id, delta_micro, kind, ref) values ($1, $2, 'adjust', 'spent')",
    )
    .bind(&id)
    .bind(-(4_500_000_i64 - 100))
    .execute(&state.db)
    .await
    .unwrap();
    let used = ai::Used {
        message_id: "msg_late".into(),
        model: "claude-haiku-5-5".into(),
        usage: newera_agent::Usage::default(),
        cost_micro: 300,
    };
    ai::settle(&state.db, &id, 1000, "late", &used)
        .await
        .unwrap();
    assert_eq!(ai::balance(&state.db, &id).await.unwrap(), 0);
    ai::settle(&state.db, &id, 1000, "late", &used)
        .await
        .unwrap();
    assert_eq!(
        ai::balance(&state.db, &id).await.unwrap(),
        0,
        "settled once"
    );
}

/// A closed account's ledger outlives it, without the account: its debits
/// still count against the month's caps and in the reconciliation.
#[tokio::test]
async fn a_purged_account_leaves_its_books() {
    let (upstream, _) = fake_anthropic().await;
    let Some((base, state)) = service(on(&upstream)).await else {
        return;
    };
    let (id, token) = account(&state, "gone@example.com").await;
    buy(&state, &id, "pay_11").await;
    assert_eq!(call(&base, &token, &request(1000)).await.0, 200);
    sqlx::query("delete from accounts where id = $1")
        .bind(&id)
        .execute(&state.db)
        .await
        .unwrap();
    let settled: i64 = sqlx::query_scalar(
        "select count(*) from credit_ledger where kind = 'settle' and account_id is null and ref is not null",
    )
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert!(settled >= 1, "the settlement is still in the books");
}
