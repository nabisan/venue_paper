mod common;
mod data;
mod delay;
mod fees;
mod orders;
mod setup;

use data::{deltas, passes_through, pro_rata, replays};
use delay::{ack_timeout, latency};
use fees::{capped, flat};
use orders::{amends, budget, fee_out_of_range, market_orders, not_ready, resting, rules, taking};
use setup::setup;

expect_test::main!(
    setup,
    not_ready,
    taking,
    fee_out_of_range,
    market_orders,
    resting,
    rules,
    budget,
    amends,
    latency,
    ack_timeout,
    deltas,
    pro_rata,
    passes_through,
    replays,
    capped,
    flat,
);
