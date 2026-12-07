//! The assistant on credits, end to end, against a real Postgres and a fake
//! Anthropic: every invariant against losing money in the built-in AI plan
//! (I1 to I9) has here the case that would break it.
//!
//! Needs `TEST_DATABASE_URL`, like `flow.rs`; without it, says so and passes.

use std::sync::{Arc, Mutex};

use newera_cloud::billing::{self, Credited, Payment};
use newera_cloud::config::{Ai, Mail};
use newera_cloud::credits::{self, Bucket, Caps, Charge, Hold};
use newera_cloud::{AppState, Config, secret};
use serde_json::{Value, json};

/// What the fake Anthropic saw, and what it answers.
#[derive(Debug, Default)]
struct Upstream {
    calls: Vec<(Option<String>, Value)>,
    status: u16,
}

type Seen = Arc<Mutex<Upstream>>;

/// An Anthropic that always answers the same usage: 1000 input tokens and 500
/// output tokens (on Haiku 5.5, 100 + 250 = 350 micro-dollars, which the
/// price table charges as its minimum, 1 credit).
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

/// A US$ 10 package: 800 credits in the topup bucket.
const PACKAGE: i64 = 800_000;

async fn kinds(state: &AppState, account_id: &str) -> Vec<(String, String, i64)> {
    sqlx::query_as(
        "select kind, bucket, delta_milli from credit_ledger where account_id = $1 order by id",
    )
    .bind(account_id)
    .fetch_all(&state.db)
    .await
    .unwrap()
}

async fn total(state: &AppState, account_id: &str) -> i64 {
    credits::balance(&state.db, account_id)
        .await
        .unwrap()
        .total()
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
    assert_eq!(total(&state, &id).await, 0);
    let (status, answer) = call(&base, &token, &request(100)).await;
    assert_eq!(status, 402, "{answer}");
    assert!(seen.lock().unwrap().calls.is_empty());
    assert!(kinds(&state, &id).await.is_empty(), "nothing reserved");
}

/// I1 and I4: with credits, the call reserves the price of its worst case
/// before it goes out, goes out with the key of the project's workspace
/// (never the person's token), and at the end the reservation comes back and
/// only the price of the real cost stays debited, with the real cost on
/// record.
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
    let names: Vec<&str> = rows.iter().map(|(k, _, _)| k.as_str()).collect();
    assert_eq!(names, ["purchase", "reserve", "refund", "settle"]);
    assert!(rows.iter().all(|(_, b, _)| b == "topup"), "{rows:?}");
    assert_eq!(rows[1].2, -rows[2].2, "the whole reservation comes back");
    assert_eq!(
        rows[3].2, -1_000,
        "350 µUS$ comes to the least price, 1 credit"
    );
    assert_eq!(total(&state, &id).await, PACKAGE - 1_000);
    let (cost, charged): (i64, i64) = sqlx::query_as(
        "select cost_micro, charged_milli from credit_usage where account_id = $1 and item = 'ai'",
    )
    .bind(&id)
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(
        (cost, charged),
        (350, 1_000),
        "the real cost beside the price"
    );
}

/// I1: the balance has to cover the price of the whole worst case, not of
/// the likely cost.
#[tokio::test]
async fn the_balance_must_cover_the_worst_case() {
    let (upstream, seen) = fake_anthropic().await;
    let Some((base, state)) = service(on(&upstream)).await else {
        return;
    };
    let (id, token) = account(&state, "little@example.com").await;
    credits::add(&state.db, &id, Bucket::Topup, 1_000, "grant", None, None)
        .await
        .unwrap();
    // 16,000 output tokens on Haiku may cost up to US$ 0.04: 12 credits.
    let (status, _) = call(&base, &token, &request(16_000)).await;
    assert_eq!(status, 402);
    assert!(seen.lock().unwrap().calls.is_empty());
    assert_eq!(total(&state, &id).await, 1_000);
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
    assert_eq!(total(&state, &id).await, PACKAGE);
}

/// I3: the daily cap on what the provider may cost holds for every account
/// together, open reservations included.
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

fn caps() -> Caps {
    Caps {
        daily_micro: u64::MAX / 4,
        monthly_micro: u64::MAX / 4,
    }
}

fn charge(milli: u64, cost_micro: u64) -> Charge {
    Charge {
        item: "ai",
        detail: json!({}),
        cost_micro,
        milli,
    }
}

/// The reservation of an action that died half way goes back to the account.
#[tokio::test]
async fn a_stale_reservation_comes_back() {
    let Some((_, state)) = service(Ai::default()).await else {
        return;
    };
    let (id, _) = account(&state, "stale@example.com").await;
    buy(&state, &id, "pay_6").await;
    sqlx::query(
        "insert into credit_ledger (account_id, bucket, delta_milli, kind, ref, created_at)
         values ($1, 'topup', -100000, 'reserve', 'dead', now() - interval '1 hour')",
    )
    .bind(&id)
    .execute(&state.db)
    .await
    .unwrap();
    assert_eq!(total(&state, &id).await, PACKAGE - 100_000);
    assert_eq!(credits::release_stale(&state.db).await.unwrap(), 1);
    assert_eq!(
        credits::release_stale(&state.db).await.unwrap(),
        0,
        "only once"
    );
    assert_eq!(total(&state, &id).await, PACKAGE);
}

/// I7: the real cost of the calls on record and the net revenue the
/// reconciliation reads from the database.
#[tokio::test]
async fn the_reconciliation_reads_the_books() {
    let (upstream, _) = fake_anthropic().await;
    let Some((base, state)) = service(on(&upstream)).await else {
        return;
    };
    let (id, token) = account(&state, "books@example.com").await;
    buy(&state, &id, "pay_7").await;
    assert_eq!(call(&base, &token, &request(1000)).await.0, 200);
    let (today, tomorrow): (String, String) = sqlx::query_as(
        "select (now() at time zone 'UTC')::date::text, ((now() at time zone 'UTC')::date + 1)::text",
    )
    .fetch_one(&state.db)
    .await
    .unwrap();
    let (cost, revenue) = newera_cloud::reconcile::ledger(&state.db, &today, &tomorrow)
        .await
        .unwrap();
    assert_eq!((cost, revenue), (350, 9_000_000));
}

/// I1: a price above the reservation is charged only the reservation, and
/// the real cost stays on record for the reconciliation.
#[tokio::test]
async fn a_charge_never_goes_past_its_reservation() {
    let Some((_, state)) = service(Ai::default()).await else {
        return;
    };
    let (id, _) = account(&state, "overrun@example.com").await;
    buy(&state, &id, "pay_8").await;
    let hold = credits::reserve(&state.db, &id, 1_000, 300, "over", caps())
        .await
        .unwrap()
        .unwrap();
    credits::settle(&state.db, &hold, &charge(5_000, 1_700))
        .await
        .unwrap();
    assert_eq!(total(&state, &id).await, PACKAGE - 1_000);
    let (cost, charged): (i64, i64) =
        sqlx::query_as("select cost_micro, charged_milli from credit_usage where ref = 'over'")
            .fetch_one(&state.db)
            .await
            .unwrap();
    assert_eq!((cost, charged), (1_700, 1_000));
}

/// The plan's credit is spent before the topup's, a reservation that spans
/// both comes back to each, and a settlement takes from the plan first.
#[tokio::test]
async fn the_plan_is_spent_first() {
    let Some((_, state)) = service(Ai::default()).await else {
        return;
    };
    let (id, _) = account(&state, "plan@example.com").await;
    buy(&state, &id, "pay_9").await;
    credits::add(
        &state.db,
        &id,
        Bucket::Plan,
        3_000,
        "grant",
        Some("month-1"),
        Some(30),
    )
    .await
    .unwrap();
    let hold = credits::reserve(&state.db, &id, 5_000, 1_000, "both", caps())
        .await
        .unwrap()
        .unwrap();
    assert_eq!((hold.plan_milli, hold.topup_milli), (3_000, 2_000));
    let mid = credits::balance(&state.db, &id).await.unwrap();
    assert_eq!((mid.plan, mid.topup), (0, PACKAGE - 2_000));
    credits::settle(&state.db, &hold, &charge(4_000, 900))
        .await
        .unwrap();
    let end = credits::balance(&state.db, &id).await.unwrap();
    assert_eq!(
        (end.plan, end.topup),
        (0, PACKAGE - 1_000),
        "3 from the plan, 1 from topup"
    );
    // A grant given a reference comes in once.
    assert!(
        !credits::add(
            &state.db,
            &id,
            Bucket::Plan,
            3_000,
            "grant",
            Some("month-1"),
            Some(30)
        )
        .await
        .unwrap()
    );
}

/// A reservation given back by the sweep and then settled by its action
/// (which took more than 15 minutes) comes back only once, and after the
/// credits were spent elsewhere the debit takes no more than is left: no
/// bucket turns negative (I1). Settling again debits nothing more.
#[tokio::test]
async fn a_late_settlement_never_takes_the_balance_below_zero() {
    let Some((_, state)) = service(Ai::default()).await else {
        return;
    };
    let (id, _) = account(&state, "late@example.com").await;
    buy(&state, &id, "pay_10").await;
    sqlx::query(
        "insert into credit_ledger (account_id, bucket, delta_milli, kind, ref, created_at)
         values ($1, 'topup', -1000, 'reserve', 'late', now() - interval '1 hour')",
    )
    .bind(&id)
    .execute(&state.db)
    .await
    .unwrap();
    assert_eq!(credits::release_stale(&state.db).await.unwrap(), 1);
    // The credits given back are spent elsewhere: 100 milli-credits left.
    sqlx::query(
        "insert into credit_ledger (account_id, bucket, delta_milli, kind, ref)
         values ($1, 'topup', $2, 'adjust', 'spent')",
    )
    .bind(&id)
    .bind(-(PACKAGE - 100))
    .execute(&state.db)
    .await
    .unwrap();
    let hold = Hold {
        reference: "late".into(),
        account_id: id.clone(),
        plan_milli: 0,
        topup_milli: 1_000,
    };
    credits::settle(&state.db, &hold, &charge(1_000, 300))
        .await
        .unwrap();
    assert_eq!(total(&state, &id).await, 0);
    credits::settle(&state.db, &hold, &charge(1_000, 300))
        .await
        .unwrap();
    assert_eq!(total(&state, &id).await, 0, "settled once");
}

/// What is left of credit past its date lapses; what was spent of it, and
/// credit still in date, stays.
#[tokio::test]
async fn credit_past_its_date_lapses() {
    let Some((_, state)) = service(Ai::default()).await else {
        return;
    };
    let (id, _) = account(&state, "lapse@example.com").await;
    // Last month's plan: 5 credits, of which 2 were spent; and a topup in date.
    sqlx::query(
        "insert into credit_ledger (account_id, bucket, delta_milli, kind, ref, expires_at)
         values ($1, 'plan', 5000, 'grant', 'm0', now() - interval '1 day'),
                ($1, 'plan', -2000, 'settle', 's0', null),
                ($1, 'topup', 7000, 'grant', 't0', now() + interval '300 days')",
    )
    .bind(&id)
    .execute(&state.db)
    .await
    .unwrap();
    assert_eq!(credits::expire_due(&state.db).await.unwrap(), 1);
    assert_eq!(
        credits::expire_due(&state.db).await.unwrap(),
        0,
        "only once"
    );
    let b = credits::balance(&state.db, &id).await.unwrap();
    assert_eq!((b.plan, b.topup), (0, 7_000));
}

/// A closed account's ledger outlives it, without the account: its usage
/// still counts against the month's caps and in the reconciliation.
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
    let kept: i64 = sqlx::query_scalar(
        "select count(*) from credit_usage where account_id is null and cost_micro = 350",
    )
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(kept, 1, "the usage is still in the books");
}

/// The admin grants credits with its token, and nobody grants without it.
#[tokio::test]
async fn only_the_admin_grants_credits() {
    let token = "a".repeat(40);
    let Some((base, state)) = service(Ai {
        credits_admin_token: Some(token.clone()),
        ..Ai::default()
    })
    .await
    else {
        return;
    };
    let (id, user) = account(&state, "beta@example.com").await;
    let grant = |bearer: String, credits: u64| {
        let base = base.clone();
        async move {
            reqwest::Client::new()
                .post(format!("{base}/admin/credits/grant"))
                .bearer_auth(bearer)
                .json(&json!({"email": "BETA@example.com", "credits": credits, "reference": "beta-1"}))
                .send()
                .await
                .unwrap()
                .status()
                .as_u16()
        }
    };
    assert_eq!(
        grant(user.clone(), 100).await,
        401,
        "an account's token is not the admin's"
    );
    assert_eq!(grant(token.clone(), 0).await, 400);
    assert_eq!(grant(token.clone(), 100).await, 200);
    assert_eq!(
        grant(token.clone(), 100).await,
        200,
        "the same reference again"
    );
    assert_eq!(total(&state, &id).await, 100_000, "granted once");
    // The panel's view.
    let shown: Value = reqwest::Client::new()
        .get(format!("{base}/credits/v1"))
        .bearer_auth(&user)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(shown["credits"], 100);
    assert_eq!(shown["statement"][0]["what"], "grant");
    assert_eq!(shown["prices"]["renders"][0]["credits"], 10);
}
