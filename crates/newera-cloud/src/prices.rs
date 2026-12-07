//! What each thing costs in credits (section 12.10 of the plan): the one
//! table, versioned, that turns a cost into a price.
//!
//! 1 credit is the reference for US$ 0.01 of *price*; what it costs us stays
//! apart, in micro-dollars, in the usage record. The two rules differ because
//! the costs do:
//!
//! - an AI request costs what its conversation weighs, so its price follows
//!   the real cost: `credits = cost × AI_MULTIPLIER ÷ US$ 0.01`, at least 1;
//! - a render costs what its quality and size make it, so its price is fixed
//!   and said before it runs, and it is never below the worst case its time
//!   limit allows.
//!
//! Changing a number here is changing the prices: [`VERSION`] goes with every
//! item charged, so the usage record says by which table.

/// The table's version, kept with every item charged.
pub const VERSION: &str = "2026-12-07";

/// Milli-credits in a credit: the ledger counts these, a person sees credits.
pub const MILLI: u64 = 1_000;

/// What a credit stands for in price, micro-dollars: US$ 0.01. Fixed for
/// real only when credits are sold (R-3); the tables are calibrated on it.
pub const CREDIT_MICRO_USD: u64 = 10_000;

/// An AI request is priced at this many times what it really cost.
pub const AI_MULTIPLIER: u64 = 3;

/// The least an AI request is charged: one credit.
pub const AI_MIN_MILLI: u64 = MILLI;

/// The price of an AI request that cost `cost_micro`, in milli-credits.
#[must_use]
pub fn ai_milli(cost_micro: u64) -> u64 {
    (cost_micro.saturating_mul(AI_MULTIPLIER * MILLI))
        .div_ceil(CREDIT_MICRO_USD)
        .max(AI_MIN_MILLI)
}

/// What a person sees for a balance in milli-credits: whole credits, rounded
/// down (never more than there is).
#[must_use]
pub fn shown_credits(milli: i64) -> i64 {
    milli.div_euclid(1_000)
}

/// What a person sees for a price in milli-credits: whole credits, rounded
/// up (never less than it will take).
#[must_use]
pub fn shown_price(milli: u64) -> u64 {
    milli.div_ceil(MILLI)
}

/// The worst a render machine may cost, micro-dollars per vCPU-second: twice
/// the estimate of section 12.4 (US$ 0.00002) until the R-0 spike measures
/// the provider. A price below the worst case its time limit allows is a loss
/// waiting to happen, and the test below refuses it.
pub const WORST_MICRO_PER_VCPU_SECOND: u64 = 40;

/// The vCPUs one render instance has (Cloudflare Containers' default cap).
pub const RENDER_VCPUS: u64 = 4;

/// A render that is sold: what it is, its fixed price, and the time limit
/// that bounds what it can cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Render {
    /// `photo`, or `video_second` for one second of video.
    pub item: &'static str,
    /// The quality the renderer is asked for.
    pub quality: &'static str,
    /// The largest image it covers, pixels.
    pub max_pixels: u64,
    /// Credits per photo, or per second of video.
    pub credits: u64,
    /// Seconds one instance may run before it is stopped (R-I3): per photo,
    /// or per second of video (24 frames).
    pub timeout_s: u64,
}

/// The renders on sale. A video is priced per second; its frames are
/// rendered a second (24 frames) per instance.
pub const RENDERS: [Render; 4] = [
    Render {
        item: "photo",
        quality: "good",
        max_pixels: 1200 * 800,
        credits: 10,
        timeout_s: 120,
    },
    Render {
        item: "photo",
        quality: "max",
        max_pixels: 1920 * 1280,
        credits: 30,
        timeout_s: 300,
    },
    Render {
        item: "video_second",
        quality: "draft",
        max_pixels: 1280 * 720,
        credits: 7,
        timeout_s: 120,
    },
    Render {
        item: "video_second",
        quality: "good",
        max_pixels: 1280 * 720,
        credits: 20,
        timeout_s: 450,
    },
];

impl Render {
    /// What one instance can cost at most: its time limit on every vCPU.
    #[must_use]
    pub fn worst_micro(&self) -> u64 {
        self.timeout_s * RENDER_VCPUS * WORST_MICRO_PER_VCPU_SECOND
    }

    /// Its price in milli-credits.
    #[must_use]
    pub fn milli(&self) -> u64 {
        self.credits * MILLI
    }
}

/// The render for `item` at `quality` that covers `pixels`, if one is sold.
#[must_use]
pub fn render(item: &str, quality: &str, pixels: u64) -> Option<Render> {
    RENDERS
        .iter()
        .copied()
        .find(|r| r.item == item && r.quality == quality && pixels <= r.max_pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every render's price covers the worst its time limit lets it cost,
    /// at the reference value of a credit (R-I2, 12.10).
    #[test]
    fn every_render_price_covers_its_worst_case() {
        for r in RENDERS {
            assert!(
                r.credits * CREDIT_MICRO_USD >= r.worst_micro(),
                "{} {}: {} credits below the worst case of {} micro-dollars",
                r.item,
                r.quality,
                r.credits,
                r.worst_micro()
            );
        }
    }

    /// An AI request is charged at least its real cost times the multiplier,
    /// and at least one credit.
    #[test]
    fn an_ai_request_is_charged_above_its_cost() {
        for cost in [0, 1, 99, 350, 3_333, 8_500, 140_000, 2_000_000] {
            let milli = ai_milli(cost);
            assert!(milli >= AI_MIN_MILLI, "{cost}");
            assert!(
                milli * CREDIT_MICRO_USD >= cost * AI_MULTIPLIER * MILLI,
                "{cost}: {milli} milli-credits"
            );
        }
        // The benchmark's average request (US$ 0.0085) comes to about 3
        // credits; a "think more" one (US$ 0.14) to 42.
        assert_eq!(shown_price(ai_milli(8_500)), 3);
        assert_eq!(shown_price(ai_milli(140_000)), 42);
    }

    /// A balance is shown rounded down and a price rounded up.
    #[test]
    fn people_see_whole_credits() {
        assert_eq!(shown_credits(2_999), 2);
        assert_eq!(shown_credits(-1), -1);
        assert_eq!(shown_price(2_001), 3);
        assert_eq!(
            render("photo", "good", 1200 * 800).map(|r| r.credits),
            Some(10)
        );
        assert!(render("photo", "good", 1920 * 1280).is_none());
    }
}
