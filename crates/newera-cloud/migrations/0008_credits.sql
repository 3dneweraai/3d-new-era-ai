-- Credits: the one currency everything paid for is counted in (section 12.10
-- of the plan). 1 credit is the reference for US$ 0.01 of price, not of cost;
-- the ledger keeps milli-credits, because an AI request comes to a fraction.
--
-- The ledger of 0007 counted micro-dollars of cost. It stays, renamed, with
-- whatever it holds (in production, nothing: AI_HOSTED_ENABLED was always
-- off), and a new one takes its name.
alter table credit_ledger rename to credit_ledger_usd;
alter index credit_ledger_account rename to credit_ledger_usd_account;
alter index credit_ledger_kind_time rename to credit_ledger_usd_kind_time;
alter index credit_ledger_ref rename to credit_ledger_usd_ref;
alter index credit_ledger_one_purchase rename to credit_ledger_usd_one_purchase;
alter index credit_ledger_one_refund rename to credit_ledger_usd_one_refund;
alter index credit_ledger_one_settle rename to credit_ledger_usd_one_settle;
alter table ai_calls rename to ai_calls_usd;
alter index ai_calls_time rename to ai_calls_usd_time;

-- Two buckets: `plan`, the monthly credit of a subscription, spent first and
-- lapsing at the end of its cycle; `topup`, credit bought in packages, spent
-- when the plan's is gone and lapsing 12 months after the purchase. A
-- bucket's balance is the sum of its rows.
--
-- Credit that comes in (`purchase`, `grant`) carries when what is left of it
-- lapses; the hourly sweep then writes an `expire` row. A call reserves its
-- price before it runs (`reserve`, negative, from the plan first), and when it
-- ends the reservation comes back (`refund`) and the price is debited
-- (`settle`). A reservation also carries the worst real cost it stands for,
-- which the global caps on what the providers may cost add up.
create table credit_ledger (
    id          bigserial primary key,
    account_id  text references accounts (id) on delete set null,
    bucket      text not null check (bucket in ('plan', 'topup')),
    delta_milli bigint not null,
    kind        text not null check (kind in ('purchase', 'grant', 'reserve', 'settle', 'refund', 'expire', 'adjust')),
    ref         text,
    expires_at  timestamptz,
    cost_micro  bigint,
    created_at  timestamptz not null default now()
);
create index credit_ledger_account on credit_ledger (account_id, bucket);
create index credit_ledger_kind_time on credit_ledger (kind, created_at);
create index credit_ledger_ref on credit_ledger (ref);
-- A payment is credited once, however often its webhook arrives; so is a
-- grant given a reference.
create unique index credit_ledger_one_purchase on credit_ledger (ref) where kind = 'purchase';
create unique index credit_ledger_one_grant on credit_ledger (ref) where kind = 'grant' and ref is not null;
-- A reservation comes back once per bucket, and is settled once per bucket.
create unique index credit_ledger_one_refund on credit_ledger (ref, bucket) where kind = 'refund';
create unique index credit_ledger_one_settle on credit_ledger (ref, bucket) where kind = 'settle';

-- Every item paid for in credits: what it really cost (micro-dollars, for the
-- margin and the reconciliation) and what it was charged (milli-credits), by
-- which version of the price table.
create table credit_usage (
    ref           text primary key,
    account_id    text references accounts (id) on delete set null,
    item          text not null,
    detail        jsonb not null default '{}',
    cost_micro    bigint not null,
    charged_milli bigint not null,
    prices        text not null,
    created_at    timestamptz not null default now()
);
create index credit_usage_time on credit_usage (created_at);
create index credit_usage_account on credit_usage (account_id, created_at);

-- A package now delivers credits.
alter table ai_payments rename column credit_micro to credit_milli;
