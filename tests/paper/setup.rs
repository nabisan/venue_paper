use expect_test::expect;
use time_ns::Span;
use venue::{Adapter, Amount, Px};
use venue_paper::{Config, Listing, Paper, Store};

use crate::common::{Script, config, option, stock};

fn made(orders: usize, lanes: usize, listings: &[Listing], config: Config) -> String {
    let mut store = Store::new(orders, lanes);
    match Paper::new(Script::new(None), &mut store, listings, config) {
        Ok(_) => "ok".to_owned(),
        Err(e) => e.to_string(),
    }
}

pub(crate) fn setup() {
    let two = [stock("SBIN"), option("NIFTY-24500-CE")];
    let mut store = Store::new(8, 2);
    let paper = Paper::new(Script::new(None), &mut store, &two, config()).expect("paper");
    println!("{:?}", paper.caps());
    println!("{:?}", paper.channels());
    println!("{:?}", paper.deadline());
    drop(paper);
    println!("8 orders, 2 listings: {}", made(8, 2, &two, config()));
    println!("no orders: {}", made(0, 2, &two, config()));
    println!("no listings: {}", made(8, 0, &[], config()));
    println!("store for one listing: {}", made(8, 1, &two, config()));
    let twice = [stock("SBIN"), stock("SBIN")];
    println!("a listing twice: {}", made(8, 2, &twice, config()));
    let mut flat = stock("SBIN");
    flat.instrument.tick = Px::lit("0");
    println!("tick 0: {}", made(8, 1, &[flat], config()));
    let mut narrow = stock("SBIN");
    narrow.span = 0;
    println!("span 0: {}", made(8, 1, &[narrow], config()));
    let back = Config {
        latency: Span::milliseconds(-1),
        ..config()
    };
    println!("latency -1 ms: {}", made(8, 2, &two, back));
    let minus = Config {
        protection: Amount::lit("-0.01"),
        ..config()
    };
    println!("protection -0.01: {}", made(8, 2, &two, minus));
    expect!(
        r"
        Caps { kinds: Kinds { market: true, ioc: true, fok: true, stop: false, trail: false }, flags: Flags { post_only: true, reduce_only: false }, amend: InPlace, address: ClientId, cancel_all: true, sep: Dash }
        [Chan(0)]
        None
        8 orders, 2 listings: ok
        no orders: store: slots: need 1 to 65534
        no listings: store: lanes: need 1 to 65535
        store for one listing: NIFTY-24500-CE: no lane left
        a listing twice: SBIN: instrument already added
        tick 0: SBIN: tick must be positive
        span 0: SBIN: span must be at least 1
        latency -1 ms: latency must not be negative
        protection -0.01: protection must not be negative
        "
    );
}
