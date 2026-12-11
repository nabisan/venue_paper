mod common;
mod data;
mod delay;
mod fees;
mod orders;
mod setup;
mod stops;

use data::{deltas, passes_through, pro_rata, replays};
use delay::{ack_timeout, latency};
use fees::{capped, flat};
use orders::{amends, budget, fee_out_of_range, market_orders, not_ready, resting, rules, taking};
use setup::setup;
use stops::{held_changes, stop_delayed, stop_fires, stop_then_market, stops_refused, trail_fires};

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
    stop_fires,
    stop_then_market,
    trail_fires,
    stops_refused,
    held_changes,
    stop_delayed,
);
