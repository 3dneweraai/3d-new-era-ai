-- Credits for the assistant built into the editor, run on the project's own
-- Anthropic key. Off until AI_HOSTED_ENABLED says otherwise.
--
-- The balance is the sum of an insert-only ledger, in micro-dollars, so it
-- never rounds and every cent can be traced to a row. A call reserves its
-- worst case before it goes out (`reserve`, negative), and when it comes back
-- the reservation is released (`refund`, the same amount back) and the real
-- cost is debited (`settle`, negative). Open reservations are the reserves
-- with no refund for the same `ref`.
--
-- A closed account's rows outlive it, without the account: the month's
-- spending they hold still counts against the caps, and the reconciliation
-- still finds every debit.
create table credit_ledger (
    id          bigserial primary key,
    account_id  text references accounts (id) on delete set null,
    delta_micro bigint not null,
    kind        text not null check (kind in ('purchase', 'reserve', 'settle', 'refund', 'grant', 'adjust')),
    ref         text,
    created_at  timestamptz not null default now()
);
create index credit_ledger_account on credit_ledger (account_id);
create index credit_ledger_kind_time on credit_ledger (kind, created_at);
create index credit_ledger_ref on credit_ledger (ref);
-- A payment is credited once, however often its webhook arrives.
create unique index credit_ledger_one_purchase on credit_ledger (ref) where kind = 'purchase';
-- A reservation is released once: a call closing and the sweep of stale
-- reservations racing for the same one cannot both give it back.
create unique index credit_ledger_one_refund on credit_ledger (ref) where kind = 'refund';
-- And settled once: a settlement tried again after a commit whose answer was
-- lost debits nothing more.
create unique index credit_ledger_one_settle on credit_ledger (ref) where kind = 'settle';

-- Every call that went through, with what the provider said it used.
create table ai_calls (
    id              text primary key,
    account_id      text references accounts (id) on delete set null,
    model           text not null,
    input_tokens    integer not null,
    cache_read      integer not null,
    cache_write     integer not null,
    output_tokens   integer not null,
    cost_micro      bigint not null,
    created_at      timestamptz not null default now()
);
create index ai_calls_time on ai_calls (created_at);

-- What came in, for the daily reconciliation: gross, the payment provider's
-- fee, and the credit delivered for it. No provider is chosen yet.
create table ai_payments (
    ref           text primary key,
    account_id    text references accounts (id) on delete set null,
    package       text not null,
    gross_micro   bigint not null,
    fee_micro     bigint not null,
    credit_micro  bigint not null,
    created_at    timestamptz not null default now()
);
