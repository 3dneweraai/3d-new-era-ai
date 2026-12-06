//! Paid credits: the interface that credits a package to the ledger (A10).
//!
//! The payment provider has not been chosen yet (and it will not be Paddle).
//! Whatever it does — checkout, webhook, the webhook's signature — goes behind
//! [`PaymentProvider`], and nothing else changes: [`credit`] records the
//! payment and the credit once, however often the webhook repeats. Nothing
//! here is wired to any provider.

use sqlx::PgPool;

/// A package on sale. Price and credit in micro-dollars; the credit is the
/// net revenue times (1 − target margin), as in section 8 of the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Package {
    pub id: &'static str,
    pub price_micro: u64,
    pub credit_micro: u64,
}

/// The stage 2 packages (US$ 10 and US$ 20), with a 50% margin over what is
/// left after an example fee (5% + US$ 0.50). Another payment provider may
/// charge another fee, and then these numbers change.
pub const PACKAGES: [Package; 2] = [
    Package {
        id: "usd10",
        price_micro: 10_000_000,
        credit_micro: 4_500_000,
    },
    Package {
        id: "usd20",
        price_micro: 20_000_000,
        credit_micro: 9_250_000,
    },
];

pub fn package(id: &str) -> Option<Package> {
    PACKAGES.iter().copied().find(|p| p.id == id)
}

/// A payment the provider confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payment {
    /// The transaction's id at the provider: what makes the credit unique.
    pub reference: String,
    pub account_id: String,
    pub package: Package,
    /// What the person paid and the provider's fee, in micro-dollars.
    pub gross_micro: u64,
    pub fee_micro: u64,
}

/// What a payment provider has to do. None is implemented: choosing one is
/// decision A10, which is still open.
pub trait PaymentProvider {
    /// A checkout link for the account to buy the package.
    fn checkout_url(&self, account_id: &str, package: Package) -> Result<String, String>;

    /// Checks a webhook's signature and says which payment it confirms, if
    /// any.
    fn confirm(&self, headers: &[(String, String)], body: &[u8])
    -> Result<Option<Payment>, String>;
}

/// Whether the payment became credit now, or had already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Credited {
    Now,
    Already,
}

fn micro(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

/// Credits the paid package to the ledger, once per reference.
pub async fn credit(db: &PgPool, payment: &Payment) -> sqlx::Result<Credited> {
    let mut tx = db.begin().await?;
    let new = sqlx::query(
        "insert into ai_payments (ref, account_id, package, gross_micro, fee_micro, credit_micro)
         values ($1, $2, $3, $4, $5, $6) on conflict (ref) do nothing",
    )
    .bind(&payment.reference)
    .bind(&payment.account_id)
    .bind(payment.package.id)
    .bind(micro(payment.gross_micro))
    .bind(micro(payment.fee_micro))
    .bind(micro(payment.package.credit_micro))
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    if !new {
        return Ok(Credited::Already);
    }
    sqlx::query(
        "insert into credit_ledger (account_id, delta_micro, kind, ref) values ($1, $2, 'purchase', $3)",
    )
    .bind(&payment.account_id)
    .bind(micro(payment.package.credit_micro))
    .bind(&payment.reference)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Credited::Now)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every package delivers less credit than the net revenue it brings: the
    /// margin exists before any call is made (section 8 of the plan).
    #[test]
    fn every_package_keeps_a_margin() {
        for p in PACKAGES {
            let fee = p.price_micro / 20 + 500_000;
            let net = p.price_micro - fee;
            assert!(
                p.credit_micro * 2 <= net + 10_000,
                "{}: credit above half the net",
                p.id
            );
        }
        assert_eq!(package("usd10").map(|p| p.credit_micro), Some(4_500_000));
        assert!(
            package("usd5").is_none(),
            "a US$ 5 package loses too much to the fixed fee"
        );
    }
}
