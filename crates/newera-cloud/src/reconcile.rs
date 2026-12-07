//! The daily reconciliation (I7): what Anthropic says the calls cost, what
//! the ledger debited from the accounts, and what money came in.
//!
//! Three numbers a day, and two alarms. If the provider's cost goes past the
//! debits by more than 5%, some call went out without being charged (or was
//! charged too little). If the month's margin — the net that came in, minus
//! the cost — falls below the minimum, the packages are too cheap. The alarm
//! goes to the error log and, with `AI_ALERT_EMAIL`, by email.

use serde_json::Value;
use sqlx::PgPool;

use crate::AppState;

/// How far the provider's cost may go past the debits before the alarm.
pub const TOLERANCE: f64 = 0.05;

/// A period's numbers, in micro-dollars.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Numbers {
    /// The cost according to Anthropic's Usage & Cost API.
    pub provider_cost: u64,
    /// What the usage record says the AI calls really cost: every call that
    /// was settled. (What the accounts were charged for them, in credits, is
    /// above it by the price table's multiplier.)
    pub debited: u64,
    /// What came in: gross minus the payment provider's fee.
    pub revenue_net: u64,
}

/// An alarm of the reconciliation.
#[derive(Debug, Clone, PartialEq)]
pub enum Alert {
    /// The provider charged more than the calls on record cost: a call went
    /// out without being settled.
    CostAboveDebits { cost: u64, debited: u64 },
    /// The month's margin fell below the minimum.
    MarginBelow { margin: f64, minimum: f64 },
}

impl Alert {
    pub fn describe(&self) -> String {
        match self {
            Self::CostAboveDebits { cost, debited } => format!(
                "Anthropic cost US$ {:.4} is above the US$ {:.4} the calls on record cost by more than {:.0}%",
                usd(*cost),
                usd(*debited),
                TOLERANCE * 100.0
            ),
            Self::MarginBelow { margin, minimum } => format!(
                "month's margin {:.1}% is below the minimum of {:.0}%",
                margin * 100.0,
                minimum * 100.0
            ),
        }
    }
}

#[allow(clippy::cast_precision_loss)]
fn usd(micro: u64) -> f64 {
    micro as f64 / 1_000_000.0
}

/// The alarms for the day and the month.
#[allow(clippy::cast_precision_loss)]
pub fn check(day: Numbers, month: Numbers, min_margin: f64) -> Vec<Alert> {
    let mut alerts = Vec::new();
    if day.provider_cost as f64 > day.debited as f64 * (1.0 + TOLERANCE) {
        alerts.push(Alert::CostAboveDebits {
            cost: day.provider_cost,
            debited: day.debited,
        });
    }
    // With no revenue in the month there is no margin to measure; a cost with
    // no revenue already raises the first alarm, since without credit bought
    // there is no debit.
    if month.revenue_net > 0 {
        let margin =
            (month.revenue_net as f64 - month.provider_cost as f64) / month.revenue_net as f64;
        if margin < min_margin {
            alerts.push(Alert::MarginBelow {
                margin,
                minimum: min_margin,
            });
        }
    }
    alerts
}

/// The real cost of the AI calls on record and the net revenue between two
/// dates (UTC, `[from, to)`).
pub async fn ledger(db: &PgPool, from: &str, to: &str) -> sqlx::Result<(u64, u64)> {
    let (debited, revenue): (i64, i64) = sqlx::query_as(
        "select
           coalesce((select sum(cost_micro) from credit_usage
                     where item = 'ai'
                       and created_at >= ($1::date)::timestamp at time zone 'UTC'
                       and created_at < ($2::date)::timestamp at time zone 'UTC'), 0)::bigint,
           coalesce((select sum(gross_micro - fee_micro) from ai_payments
                     where created_at >= ($1::date)::timestamp at time zone 'UTC'
                       and created_at < ($2::date)::timestamp at time zone 'UTC'), 0)::bigint",
    )
    .bind(from)
    .bind(to)
    .fetch_one(db)
    .await?;
    Ok((
        u64::try_from(debited).unwrap_or(0),
        u64::try_from(revenue).unwrap_or(0),
    ))
}

/// Adds up the `amount` (US cents, as decimal text) of the cost report's
/// rows, in micro-dollars. The analytics endpoint nests it in each row's
/// `cost`; the older cost report had it on the row.
pub fn cost_from_report(report: &Value) -> u64 {
    let cents: f64 = report
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|row| {
            let amount = row
                .get("cost")
                .and_then(|c| c.get("amount"))
                .or_else(|| row.get("amount"))?;
            amount
                .as_str()
                .and_then(|s| s.parse::<f64>().ok())
                .or_else(|| amount.as_f64())
        })
        .sum();
    cents_to_micro(cents)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn cents_to_micro(cents: f64) -> u64 {
    (cents * 10_000.0).round().max(0.0) as u64
}

/// The hosted workspace's cost between two dates, from the Usage & Cost API
/// (beta) with the admin key, following its pages.
pub async fn provider_cost(app: &AppState, from: &str, to: &str) -> anyhow::Result<u64> {
    let ai = &app.config.ai;
    let key = ai
        .admin_key
        .as_deref()
        .ok_or_else(|| anyhow::anyhow!("no ANTHROPIC_ADMIN_KEY"))?;
    let mut total = 0;
    let mut page: Option<String> = None;
    loop {
        let mut query: Vec<(&str, String)> = vec![
            ("starting_at", format!("{from}T00:00:00Z")),
            ("ending_at", format!("{to}T00:00:00Z")),
            ("limit", "1000".to_owned()),
        ];
        if let Some(ws) = &ai.workspace_id {
            query.push(("workspace_ids[]", ws.clone()));
        }
        if let Some(p) = &page {
            query.push(("page", p.clone()));
        }
        let mut url = url::Url::parse(&format!(
            "{}/v1/organizations/analytics/cost",
            ai.anthropic_url
        ))?;
        url.query_pairs_mut().extend_pairs(&query);
        let answer: Value = app
            .ai_http
            .get(url)
            .header("x-api-key", key)
            .header("anthropic-version", newera_agent::anthropic::API_VERSION)
            .header("anthropic-beta", "analytics-usage-cost-2026-08-24")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        total += cost_from_report(&answer);
        page = answer
            .get("has_more")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            .then(|| {
                answer
                    .get("next_page")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .flatten();
        if page.is_none() {
            return Ok(total);
        }
    }
}

/// How many past days each run checks again. The provider's figures can
/// take up to 24 hours to land and are revised after; a run that failed
/// leaves its day to the next ones.
pub const DAYS_CHECKED: i32 = 3;

/// Reconciles each of the last [`DAYS_CHECKED`] days (UTC) and the month up to
/// yesterday, and raises the alarm when there is one. A day whose figures
/// arrived late, or whose run failed, is checked again on the days after.
pub async fn run_daily(app: &AppState) -> anyhow::Result<Vec<Alert>> {
    let (today, month_start): (String, String) = sqlx::query_as(
        "select (now() at time zone 'UTC')::date::text,
                date_trunc('month', (now() at time zone 'UTC')::date - 1)::date::text",
    )
    .fetch_one(&app.db)
    .await?;
    let (m_debited, m_revenue) = ledger(&app.db, &month_start, &today).await?;
    let month = Numbers {
        provider_cost: provider_cost(app, &month_start, &today).await?,
        debited: m_debited,
        revenue_net: m_revenue,
    };
    let mut alerts = Vec::new();
    let mut said = Vec::new();
    for back in (1..=DAYS_CHECKED).rev() {
        let (from, to): (String, String) = sqlx::query_as(
            "select ((now() at time zone 'UTC')::date - $1)::text,
                    ((now() at time zone 'UTC')::date - $1 + 1)::text",
        )
        .bind(back)
        .fetch_one(&app.db)
        .await?;
        let (debited, revenue_net) = ledger(&app.db, &from, &to).await?;
        let day = Numbers {
            provider_cost: provider_cost(app, &from, &to).await?,
            debited,
            revenue_net,
        };
        tracing::info!(
            "reconciliation {from}: cost US$ {:.4}, debits US$ {:.4}, net revenue US$ {:.4}",
            usd(day.provider_cost),
            usd(day.debited),
            usd(day.revenue_net)
        );
        // The month's margin is said once, with the most recent day.
        let month_now = if back == 1 { month } else { Numbers::default() };
        for alert in check(day, month_now, app.config.ai.min_margin) {
            tracing::error!("reconciliation {from}: {}", alert.describe());
            said.push(format!("{from}: {}", alert.describe()));
            alerts.push(alert);
        }
    }
    if !said.is_empty()
        && let Some(to) = &app.config.ai.alert_email
        && let Err(err) = crate::mail::send_text(
            &app.http,
            &app.config.mail,
            to,
            &format!("3D New Era: reconciliation alarm up to {today}"),
            &said.join("\n"),
        )
        .await
    {
        tracing::error!("reconciliation: the alarm email did not go out: {err}");
    }
    Ok(alerts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(provider_cost: u64, debited: u64, revenue_net: u64) -> Numbers {
        Numbers {
            provider_cost,
            debited,
            revenue_net,
        }
    }

    /// Up to 5% of difference is noise (rounding, the report's delay); above
    /// that, a call went out uncharged.
    #[test]
    fn cost_above_debits_raises_the_alarm() {
        assert!(check(n(1_040_000, 1_000_000, 0), n(0, 0, 0), 0.4).is_empty());
        let alerts = check(n(1_060_000, 1_000_000, 0), n(0, 0, 0), 0.4);
        assert!(
            matches!(alerts[..], [Alert::CostAboveDebits { .. }]),
            "{alerts:?}"
        );
        // Cost with no debit at all: the hosted assistant spent and charged no
        // one.
        assert_eq!(check(n(1, 0, 0), n(0, 0, 0), 0.4).len(), 1);
    }

    /// A month's margin below the minimum is an alarm; above it, silence.
    #[test]
    fn a_thin_month_raises_the_alarm() {
        assert!(check(n(0, 0, 0), n(5_000_000, 5_000_000, 10_000_000), 0.4).is_empty());
        let alerts = check(n(0, 0, 0), n(7_000_000, 7_000_000, 10_000_000), 0.4);
        assert!(
            matches!(alerts[..], [Alert::MarginBelow { .. }]),
            "{alerts:?}"
        );
        assert!(alerts[0].describe().contains("30.0%"));
    }

    /// The report gives cents as decimal text, row by row.
    #[test]
    fn the_cost_report_adds_up_in_cents() {
        let report = serde_json::json!({
            "data": [{"amount": "123.45"}, {"amount": "0.55"}, {"other": 1}],
            "has_more": false
        });
        assert_eq!(cost_from_report(&report), 1_240_000);
    }

    /// The analytics endpoint nests the amount in each row's `cost`.
    #[test]
    fn the_analytics_report_nests_the_amount() {
        let report = serde_json::json!({
            "data": [{"cost": {"amount": "123.45", "list_amount": "130.00"}}, {"cost": {"amount": "0.55"}}],
            "has_more": false
        });
        assert_eq!(cost_from_report(&report), 1_240_000);
    }
}
