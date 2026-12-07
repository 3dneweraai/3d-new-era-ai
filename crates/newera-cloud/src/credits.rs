//! The credits ledger (section 12.10 of the plan): one balance, in
//! milli-credits, for everything paid for — AI requests and renders.
//!
//! Two buckets: `plan` (the monthly credit of a subscription, spent first,
//! lapsing at the end of its cycle) and `topup` (packages, lapsing 12 months
//! after the purchase). Every action reserves its price before it runs, from
//! the plan first; when it ends the reservation comes back and the price is
//! debited, never more than was reserved, so no bucket turns negative. What
//! the action really cost goes to the usage record, in micro-dollars, beside
//! what it was charged.
//!
//! One lock puts reservations, settlements, the sweep of stale reservations
//! and expiry in a line: whoever holds it sees the books as they are.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::{AppState, oauth, prices};

/// The lock every change to the books takes.
const BOOKS_LOCK: i64 = 7_006_007;

/// A reservation open for longer than this belongs to an action that died
/// half way (the service restarted): it goes back to the account. Longer
/// than an action can live: the provider's 10 minutes, plus the settlement's
/// retries.
pub const STALE_MINUTES: i32 = 15;

/// The two buckets credit is kept in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bucket {
    Plan,
    Topup,
}

impl Bucket {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Plan => "plan",
            Self::Topup => "topup",
        }
    }

    /// The bucket named `name`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "plan" => Some(Self::Plan),
            "topup" => Some(Self::Topup),
            _ => None,
        }
    }
}

/// An account's balance, milli-credits, per bucket. Open reservations are
/// already out of it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
pub struct Balance {
    pub plan: i64,
    pub topup: i64,
}

impl Balance {
    #[must_use]
    pub fn total(self) -> i64 {
        self.plan + self.topup
    }
}

/// Why a reservation could not be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The balance does not cover the price (I1).
    Balance,
    /// What the providers would cost today, open reservations included,
    /// would pass the cap (I3).
    DailyCap,
    /// The month's would too (I3).
    MonthlyCap,
}

/// The caps on what the providers may cost, every account together,
/// micro-dollars of real cost (not credits).
#[derive(Debug, Clone, Copy)]
pub struct Caps {
    pub daily_micro: u64,
    pub monthly_micro: u64,
}

/// What a reservation took, from each bucket: what comes back and what a
/// settlement may debit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hold {
    pub reference: String,
    pub account_id: String,
    pub plan_milli: u64,
    pub topup_milli: u64,
}

impl Hold {
    #[must_use]
    pub fn milli(&self) -> u64 {
        self.plan_milli + self.topup_milli
    }
}

/// What an action was, what it really cost and what it is charged.
#[derive(Debug, Clone)]
pub struct Charge {
    /// `ai`, `render_photo`, `render_video`…
    pub item: &'static str,
    /// What it was: the model and its tokens, the render's size…
    pub detail: Value,
    /// What it really cost, micro-dollars.
    pub cost_micro: u64,
    /// What it is charged, milli-credits; never more than the hold.
    pub milli: u64,
}

fn signed(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

fn unsigned(v: i64) -> u64 {
    u64::try_from(v).unwrap_or(0)
}

/// Takes the books' lock for the transaction, waiting 10 seconds at most: an
/// action never waits long enough in line for its reservation to look stale.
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

async fn balance_in(tx: &mut sqlx::PgConnection, account_id: &str) -> sqlx::Result<Balance> {
    let (plan, topup): (i64, i64) = sqlx::query_as(
        "select
           coalesce(sum(delta_milli) filter (where bucket = 'plan'), 0)::bigint,
           coalesce(sum(delta_milli) filter (where bucket = 'topup'), 0)::bigint
         from credit_ledger where account_id = $1",
    )
    .bind(account_id)
    .fetch_one(tx)
    .await?;
    Ok(Balance { plan, topup })
}

/// The account's balance.
pub async fn balance(db: &PgPool, account_id: &str) -> sqlx::Result<Balance> {
    let mut conn = db.acquire().await?;
    balance_in(&mut conn, account_id).await
}

#[derive(Debug, Clone, Copy)]
enum Period {
    Day,
    Month,
}

/// What the providers cost in the period (the usage record) plus the worst
/// real cost of every reservation still open: what the global caps compare
/// against.
async fn committed(tx: &mut sqlx::PgConnection, period: Period) -> sqlx::Result<i64> {
    let query = match period {
        Period::Day => {
            "select (
                coalesce((select sum(cost_micro) from credit_usage
                          where created_at >= date_trunc('day', now())), 0)
              + coalesce((select sum(r.cost_micro) from credit_ledger r
                          where r.kind = 'reserve' and r.cost_micro is not null
                            and not exists (select 1 from credit_ledger f
                                            where f.kind = 'refund' and f.ref = r.ref
                                              and f.bucket = r.bucket)), 0)
            )::bigint"
        }
        Period::Month => {
            "select (
                coalesce((select sum(cost_micro) from credit_usage
                          where created_at >= date_trunc('month', now())), 0)
              + coalesce((select sum(r.cost_micro) from credit_ledger r
                          where r.kind = 'reserve' and r.cost_micro is not null
                            and not exists (select 1 from credit_ledger f
                                            where f.kind = 'refund' and f.ref = r.ref
                                              and f.bucket = r.bucket)), 0)
            )::bigint"
        }
    };
    sqlx::query_scalar(query).fetch_one(tx).await
}

/// Reserves `milli` milli-credits for the action `reference`, from the plan
/// first, if the balance covers it and the action's worst real cost
/// (`worst_micro`) fits the caps (I1, I3).
pub async fn reserve(
    db: &PgPool,
    account_id: &str,
    milli: u64,
    worst_micro: u64,
    reference: &str,
    caps: Caps,
) -> sqlx::Result<Result<Hold, Refusal>> {
    let mut tx = db.begin().await?;
    lock_books(&mut tx).await?;
    let balance = balance_in(&mut tx, account_id).await?;
    if balance.total() < signed(milli) {
        return Ok(Err(Refusal::Balance));
    }
    let worst = signed(worst_micro);
    if committed(&mut tx, Period::Day).await? + worst > signed(caps.daily_micro) {
        return Ok(Err(Refusal::DailyCap));
    }
    if committed(&mut tx, Period::Month).await? + worst > signed(caps.monthly_micro) {
        return Ok(Err(Refusal::MonthlyCap));
    }
    let plan_milli = milli.min(unsigned(balance.plan));
    let topup_milli = milli - plan_milli;
    // The worst cost goes on the first row only: the caps add it up once.
    let mut cost = Some(worst);
    for (bucket, take) in [(Bucket::Plan, plan_milli), (Bucket::Topup, topup_milli)] {
        if take == 0 {
            continue;
        }
        // Stamped when it is written, not when the transaction began: the
        // time spent waiting for the lock does not age the reservation.
        sqlx::query(
            "insert into credit_ledger (account_id, bucket, delta_milli, kind, ref, cost_micro, created_at)
             values ($1, $2, $3, 'reserve', $4, $5, clock_timestamp())",
        )
        .bind(account_id)
        .bind(bucket.name())
        .bind(-signed(take))
        .bind(reference)
        .bind(cost.take())
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(Ok(Hold {
        reference: reference.to_owned(),
        account_id: account_id.to_owned(),
        plan_milli,
        topup_milli,
    }))
}

/// Gives back what `hold` reserved, bucket by bucket; once, however often it
/// is called. Returns, per bucket, whether this call gave it back (false:
/// it had come back already).
async fn give_back(tx: &mut sqlx::PgConnection, hold: &Hold) -> sqlx::Result<[bool; 2]> {
    let mut released = [true, true];
    for (i, (bucket, milli)) in [
        (Bucket::Plan, hold.plan_milli),
        (Bucket::Topup, hold.topup_milli),
    ]
    .into_iter()
    .enumerate()
    {
        if milli == 0 {
            continue;
        }
        released[i] = sqlx::query(
            "insert into credit_ledger (account_id, bucket, delta_milli, kind, ref)
             values ($1, $2, $3, 'refund', $4)
             on conflict (ref, bucket) where kind = 'refund' do nothing",
        )
        .bind(&hold.account_id)
        .bind(bucket.name())
        .bind(signed(milli))
        .bind(&hold.reference)
        .execute(&mut *tx)
        .await?
        .rows_affected()
            == 1;
    }
    Ok(released)
}

/// Gives back the reservation of an action that did not happen.
pub async fn refund(db: &PgPool, hold: &Hold) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    lock_books(&mut tx).await?;
    give_back(&mut tx, hold).await?;
    tx.commit().await
}

/// Closes the action: gives the reservation back, debits its price (plan
/// first) and records what it cost, in one transaction. The price never goes
/// past the reservation, so no bucket turns negative (I1).
///
/// If the sweep already gave the reservation back (the action outlived
/// [`STALE_MINUTES`]), those credits may have been spent since: the debit then
/// takes no more than each bucket holds, and the usage record keeps the real
/// cost for the reconciliation. Settling twice (a retry after a commit whose
/// answer was lost) changes nothing the second time.
pub async fn settle(db: &PgPool, hold: &Hold, charge: &Charge) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    lock_books(&mut tx).await?;
    let settled: bool =
        sqlx::query_scalar("select exists (select 1 from credit_usage where ref = $1)")
            .bind(&hold.reference)
            .fetch_one(&mut *tx)
            .await?;
    if settled {
        return Ok(());
    }
    if charge.milli > hold.milli() {
        tracing::error!(
            reference = hold.reference,
            price = charge.milli,
            reserved = hold.milli(),
            "credits: the price came above the reservation; charged the reservation"
        );
    }
    let released = give_back(&mut tx, hold).await?;
    let now = balance_in(&mut tx, &hold.account_id).await?;
    let mut left = charge.milli.min(hold.milli());
    let mut charged = 0;
    // Plan first, then topup; a bucket whose reservation the sweep gave back
    // pays only what it still holds.
    for (i, (bucket, reserved, holds)) in [
        (Bucket::Plan, hold.plan_milli, now.plan),
        (Bucket::Topup, hold.topup_milli, now.topup),
    ]
    .into_iter()
    .enumerate()
    {
        let room = if released[i] {
            reserved.min(unsigned(holds))
        } else {
            unsigned(holds)
        };
        let take = left.min(room);
        if take == 0 {
            continue;
        }
        sqlx::query(
            "insert into credit_ledger (account_id, bucket, delta_milli, kind, ref)
             values ($1, $2, $3, 'settle', $4)
             on conflict (ref, bucket) where kind = 'settle' do nothing",
        )
        .bind(&hold.account_id)
        .bind(bucket.name())
        .bind(-signed(take))
        .bind(&hold.reference)
        .execute(&mut *tx)
        .await?;
        left -= take;
        charged += take;
    }
    if left > 0 {
        tracing::error!(
            reference = hold.reference,
            uncharged = left,
            "credits: an action outlived its reservation and the balance no longer covers it"
        );
    }
    sqlx::query(
        "insert into credit_usage (ref, account_id, item, detail, cost_micro, charged_milli, prices)
         values ($1, $2, $3, $4, $5, $6, $7) on conflict (ref) do nothing",
    )
    .bind(&hold.reference)
    .bind(&hold.account_id)
    .bind(charge.item)
    .bind(&charge.detail)
    .bind(signed(charge.cost_micro))
    .bind(signed(charged))
    .bind(crate::prices::VERSION)
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

/// Gives back the reservations that have been open for too long, bucket by
/// bucket.
pub async fn release_stale(db: &PgPool) -> sqlx::Result<u64> {
    let mut tx = db.begin().await?;
    lock_books(&mut tx).await?;
    let done = sqlx::query(
        "insert into credit_ledger (account_id, bucket, delta_milli, kind, ref)
         select r.account_id, r.bucket, -r.delta_milli, 'refund', r.ref from credit_ledger r
         where r.kind = 'reserve'
           and r.created_at < now() - make_interval(mins => $1)
           and not exists (select 1 from credit_ledger f
                           where f.kind = 'refund' and f.ref = r.ref and f.bucket = r.bucket)
         on conflict (ref, bucket) where kind = 'refund' do nothing",
    )
    .bind(STALE_MINUTES)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(done.rows_affected())
}

/// Credit coming in: `kind` is `purchase` or `grant`; what is left of it
/// lapses `lapses_in_days` from now (never, without). With a `reference`, it
/// comes in once however often it is asked (a repeated webhook, a repeated
/// grant). Returns whether it came in now.
pub async fn add(
    db: &PgPool,
    account_id: &str,
    bucket: Bucket,
    milli: u64,
    kind: &'static str,
    reference: Option<&str>,
    lapses_in_days: Option<i32>,
) -> sqlx::Result<bool> {
    let new = sqlx::query(
        "insert into credit_ledger (account_id, bucket, delta_milli, kind, ref, expires_at)
         values ($1, $2, $3, $4, $5, now() + make_interval(days => $6))
         on conflict do nothing",
    )
    .bind(account_id)
    .bind(bucket.name())
    .bind(signed(milli))
    .bind(kind)
    .bind(reference)
    .bind(lapses_in_days)
    .execute(db)
    .await?
    .rows_affected()
        == 1;
    Ok(new)
}

/// Lapses what is left of credit past its date. Credit is spent oldest
/// first, so what lapses is what came in before the date and was neither
/// spent nor lapsed already — never more than the bucket holds now. Run once
/// an hour; the plan's monthly turn is this plus the new month's grant.
pub async fn expire_due(db: &PgPool) -> sqlx::Result<u64> {
    let mut tx = db.begin().await?;
    lock_books(&mut tx).await?;
    let done = sqlx::query(
        "insert into credit_ledger (account_id, bucket, delta_milli, kind)
         select account_id, bucket, -due, 'expire' from (
           select account_id, bucket,
             least(
               greatest(
                 coalesce(sum(delta_milli) filter (
                   where kind in ('purchase', 'grant') and expires_at <= now()), 0)
                 + coalesce(sum(delta_milli) filter (where kind in ('settle', 'expire')), 0),
                 0),
               greatest(sum(delta_milli), 0)) as due
           from credit_ledger where account_id is not null
           group by account_id, bucket
         ) d where due > 0",
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(done.rows_affected())
}

/// One line of an account's statement.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, sqlx::FromRow)]
pub struct Line {
    /// When, UTC, RFC 3339.
    pub at: String,
    /// `purchase`, `grant`, `expire`, `adjust`, or the item charged (`ai`,
    /// `render_photo`…).
    pub what: String,
    pub bucket: String,
    /// Milli-credits in (positive) or out (negative).
    pub milli: i64,
}

/// The account's statement, newest first: credit coming in and lapsing, and
/// each item charged (reservations and their return are left out: they net
/// to zero once an action ends).
pub async fn statement(db: &PgPool, account_id: &str, limit: i64) -> sqlx::Result<Vec<Line>> {
    sqlx::query_as(
        "select to_char(l.created_at at time zone 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') as at,
                coalesce(u.item, l.kind) as what, l.bucket, l.delta_milli as milli
         from credit_ledger l left join credit_usage u on u.ref = l.ref and l.kind = 'settle'
         where l.account_id = $1 and l.kind not in ('reserve', 'refund')
         order by l.id desc limit $2",
    )
    .bind(account_id)
    .bind(limit)
    .fetch_all(db)
    .await
}

/// `GET /credits/v1`: the account's credits, its latest statement and the
/// price of each render, for the editor's Credits panel.
pub async fn show(State(app): State<AppState>, headers: HeaderMap) -> Response {
    let Some(account) = oauth::bearer(&app, &headers).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let (Ok(balance), Ok(lines)) = (
        balance(&app.db, &account.id).await,
        statement(&app.db, &account.id, 100).await,
    ) else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let renders: Vec<Value> = prices::RENDERS
        .iter()
        .map(|r| {
            json!({
                "item": r.item,
                "quality": r.quality,
                "max_pixels": r.max_pixels,
                "credits": r.credits,
            })
        })
        .collect();
    axum::Json(json!({
        "credits": prices::shown_credits(balance.total()),
        "plan": prices::shown_credits(balance.plan),
        "topup": prices::shown_credits(balance.topup),
        "statement": lines,
        "prices": {"version": prices::VERSION, "renders": renders},
        "ai_enabled": app.config.ai.on(),
    }))
    .into_response()
}

/// What `POST /admin/credits/grant` takes.
#[derive(Debug, serde::Deserialize)]
pub struct Grant {
    /// The account, by its email.
    pub email: String,
    /// Whole credits.
    pub credits: u64,
    /// `plan` or `topup` (default).
    #[serde(default)]
    pub bucket: Option<String>,
    /// Days until what is left lapses (default: 30 for plan, 365 for topup).
    #[serde(default)]
    pub days: Option<i32>,
    /// Makes a repeated grant come in once.
    #[serde(default)]
    pub reference: Option<String>,
}

/// The most one grant may give, credits: a typo is not a fortune.
pub const GRANT_MAX: u64 = 100_000;

/// `POST /admin/credits/grant`: credits for an account, for tests and the
/// beta before anything is sold. Only with `CREDITS_ADMIN_TOKEN` as the
/// bearer; without that variable, nobody can.
pub async fn grant(
    State(app): State<AppState>,
    headers: HeaderMap,
    axum::Json(grant): axum::Json<Grant>,
) -> Response {
    let Some(expected) = app.config.ai.credits_admin_token.as_deref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let given = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or_default();
    // Compared as hashes: the time it takes says nothing about the token.
    if crate::secret::hash(given.trim()) != crate::secret::hash(expected) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let bucket = match grant.bucket.as_deref() {
        None => Bucket::Topup,
        Some(name) => match Bucket::parse(name) {
            Some(b) => b,
            None => return (StatusCode::BAD_REQUEST, "bucket: plan or topup").into_response(),
        },
    };
    if grant.credits == 0 || grant.credits > GRANT_MAX {
        return (
            StatusCode::BAD_REQUEST,
            format!("credits: 1 to {GRANT_MAX}"),
        )
            .into_response();
    }
    let days = grant.days.unwrap_or(match bucket {
        Bucket::Plan => 30,
        Bucket::Topup => crate::billing::TOPUP_DAYS,
    });
    let account: Option<String> =
        match sqlx::query_scalar("select id from accounts where lower(email) = lower($1)")
            .bind(grant.email.trim())
            .fetch_optional(&app.db)
            .await
        {
            Ok(found) => found,
            Err(_) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
        };
    let Some(account) = account else {
        return (StatusCode::NOT_FOUND, "no account with that email").into_response();
    };
    let added = add(
        &app.db,
        &account,
        bucket,
        grant.credits * prices::MILLI,
        "grant",
        grant.reference.as_deref(),
        Some(days),
    )
    .await;
    match (added, balance(&app.db, &account).await) {
        (Ok(now), Ok(balance)) => {
            tracing::info!(
                account,
                credits = grant.credits,
                bucket = bucket.name(),
                granted = now,
                "credits: granted by the admin"
            );
            axum::Json(json!({
                "granted": now,
                "credits": prices::shown_credits(balance.total()),
            }))
            .into_response()
        }
        _ => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
