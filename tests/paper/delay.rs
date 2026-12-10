use expect_test::expect;
use time_ns::Span;
use venue::Side;
use venue_paper::{Config, Store};

use crate::common::{Desk, config, stock};

const BOOK: &str = "book SBIN 100x300 99.95x100 | 100.10x40 100.15x60";

pub(crate) fn latency() {
    let mut store = Store::new(8, 1);
    let slow = Config {
        latency: Span::milliseconds(5),
        ..config()
    };
    let mut d = Desk::new(&mut store, &[stock("SBIN")], slow);
    d.up();
    d.feed(BOOK);
    println!("marketable when sent, the ask is gone when it arrives");
    d.limit(1, Side::Buy, "40", "SBIN", "100.10");
    d.deadline();
    d.feed("book SBIN 100x300 99.95x100 | 100.15x60");
    d.wait(4);
    d.tick();
    d.own(1);
    d.deadline();
    println!("a cancel that loses the race with a fill");
    d.cancel(1);
    d.feed("book SBIN 100x300 99.95x100 | 100.05x100 100.15x60");
    d.wait(4);
    d.tick();
    println!("an order due before a packet is matched before it");
    d.limit(2, Side::Buy, "10", "SBIN", "100.05");
    d.wait(8);
    d.feed("book SBIN 100x300 99.95x100 | 100.15x60");
    d.own(2);
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 100x300 99.95x100 | 100.10x40 100.15x60
        marketable when sent, the ask is gone when it arrives
        t3 c1 buy 40 SBIN limit 100.1 gtc
          deadline t8
        t4 book SBIN 100x300 99.95x100 | 100.15x60
        t9 tick
            t8 c1 accepted P1
          c1: buy 40 @ 100.1, filled 0, ahead 0
          deadline t2003
        a cancel that loses the race with a fill
        t10 cancel c1
        t11 book SBIN 100x300 99.95x100 | 100.05x100 100.15x60
            t11 c1 filled buy 40 SBIN @ 100.1 maker, fee 2.002 INR, E1 P1, leaves 0
        t16 tick
            t15 c1 cancel rejected: venue 2 unknown order
        an order due before a packet is matched before it
        t17 c2 buy 10 SBIN limit 100.05 gtc
        t26 book SBIN 100x300 99.95x100 | 100.15x60
            t22 c2 accepted P2
            t22 c2 filled buy 10 SBIN @ 100.05 taker, fee 1.0005 INR, E2 P2, leaves 0
          c2: not open
        "
    );
}

pub(crate) fn ack_timeout() {
    let mut store = Store::new(8, 1);
    let slow = Config {
        latency: Span::milliseconds(5),
        ack_timeout: Span::milliseconds(3),
        ..config()
    };
    let mut d = Desk::new(&mut store, &[stock("SBIN")], slow);
    d.up();
    d.feed(BOOK);
    d.limit(1, Side::Buy, "10", "SBIN", "100");
    d.deadline();
    d.wait(2);
    d.tick();
    d.cancel(1);
    d.deadline();
    d.wait(1);
    d.tick();
    d.cancel(1);
    d.wait(4);
    d.tick();
    d.deadline();
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 100x300 99.95x100 | 100.10x40 100.15x60
        t3 c1 buy 10 SBIN limit 100 gtc
          deadline t6
        t6 tick
            t6 c1 unknown
        t7 cancel c1
            t7 c1 cancel rejected: denied Pending
          deadline t8
        t9 tick
            t8 c1 accepted P1
        t10 cancel c1
        t15 tick
            t15 c1 canceled
          deadline -
        "
    );
}
