use expect_test::expect;
use time_ns::Span;
use venue::{Amount, Basis, Command, Gap, Order, OrderKind, Out, Px, Side, Then, Tif};
use venue_paper::{Capped, Config, Fees, Listing, Paper, Store};

use crate::common::{Desk, Script, config, fees, option, pct, stock, stop, trail, within};

const BOOK: &str = "book SBIN 100x300 99.95x100 | 100.10x40 100.15x60 100.20x80";

pub(crate) fn stop_fires() {
    let mut store = Store::new(8, 1);
    let mut d = Desk::new(&mut store, &[stock("SBIN")], config());
    d.up();
    d.feed(BOOK);
    d.feed("trade SBIN 10 @ 100 sell");
    println!("a sell stop at 99.9 that becomes a limit 0.2 under its trigger");
    d.send(stop(1, Side::Sell, "80", "SBIN", "99.9", within("0.2")));
    d.own(1);
    println!("a book change alone fires nothing");
    d.feed("book SBIN 99.85x50 99.80x100 | 99.95x40");
    d.own(1);
    println!("a trade at or under the trigger fires it: a limit sell at 99.7");
    d.feed("trade SBIN 20 @ 99.85 sell");
    d.own(1);
    println!("a sell stop with no distance rests at its trigger and fills as a maker");
    d.send(stop(2, Side::Sell, "10", "SBIN", "99.8", within("0")));
    d.feed("book SBIN 99.75x50 | 99.80x20 99.95x40");
    d.feed("trade SBIN 5 @ 99.8 buy");
    d.own(2);
    d.feed("trade SBIN 30 @ 99.8 buy");
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 100x300 99.95x100 | 100.10x40 100.15x60 100.20x80
        t3 trade SBIN 10 @ 100 sell
        a sell stop at 99.9 that becomes a limit 0.2 under its trigger
        t4 c1 sell 80 SBIN stop 99.9 then within 0.2 gtc
            t4 c1 accepted P1
          c1: sell 80 held, trigger 99.9
        a book change alone fires nothing
        t5 book SBIN 99.85x50 99.80x100 | 99.95x40
          c1: sell 80 held, trigger 99.9
        a trade at or under the trigger fires it: a limit sell at 99.7
        t6 trade SBIN 20 @ 99.85 sell
            t6 c1 triggered at 99.9
            t6 c1 filled sell 50 SBIN @ 99.85 taker, fee 9.985 INR, E1 P1, leaves 30
            t6 c1 filled sell 30 SBIN @ 99.8 taker, fee 5.988 INR, E2 P1, leaves 0
          c1: not open
        a sell stop with no distance rests at its trigger and fills as a maker
        t7 c2 sell 10 SBIN stop 99.8 then within 0 gtc
            t7 c2 accepted P2
        t8 book SBIN 99.75x50 | 99.80x20 99.95x40
        t9 trade SBIN 5 @ 99.8 buy
            t9 c2 triggered at 99.8
          c2: sell 10 @ 99.8, filled 0, ahead 20
        t10 trade SBIN 30 @ 99.8 buy
            t10 c2 filled sell 10 SBIN @ 99.8 maker, fee -0.0998 INR, E3 P2, leaves 0
        "
    );
}

pub(crate) fn stop_then_market() {
    let mut store = Store::new(8, 2);
    let listings = [stock("SBIN"), option("NIFTY-24500-CE")];
    let mut d = Desk::new(&mut store, &listings, config());
    d.up();
    d.feed("book SBIN 99.85x50 | 99.95x40 100x60 103x500");
    d.feed("trade SBIN 10 @ 99.85 sell");
    println!("a buy stop that becomes a market order; protection is 3 % of the last trade");
    println!("when the stop arrived: a band of 2.95");
    d.send(Order {
        tif: Tif::Ioc,
        ..stop(1, Side::Buy, "150", "SBIN", "99.95", Then::Market)
    });
    d.own(1);
    println!("fired by a trade at 99.95, it takes up to 102.9; ioc cancels what is left");
    d.feed("trade SBIN 5 @ 99.95 buy");
    d.own(1);
    println!("an option takes the same stop; gtc, so what is left rests at the band price");
    d.feed("book NIFTY-24500-CE 120x150 | 121x75");
    d.feed("trade NIFTY-24500-CE 75 @ 120 sell");
    d.send(stop(
        2,
        Side::Sell,
        "225",
        "NIFTY-24500-CE",
        "115",
        Then::Market,
    ));
    d.feed("book NIFTY-24500-CE 114x75 112x75 100x750 | 116x75");
    d.feed("trade NIFTY-24500-CE 75 @ 114 sell");
    d.own(2);
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 99.85x50 | 99.95x40 100x60 103x500
        t3 trade SBIN 10 @ 99.85 sell
        a buy stop that becomes a market order; protection is 3 % of the last trade
        when the stop arrived: a band of 2.95
        t4 c1 buy 150 SBIN stop 99.95 then market ioc
            t4 c1 accepted P1
          c1: buy 150 held, trigger 99.95
        fired by a trade at 99.95, it takes up to 102.9; ioc cancels what is left
        t5 trade SBIN 5 @ 99.95 buy
            t5 c1 triggered at 99.95
            t5 c1 filled buy 40 SBIN @ 99.95 taker, fee 3.998 INR, E1 P1, leaves 110
            t5 c1 filled buy 60 SBIN @ 100 taker, fee 6 INR, E2 P1, leaves 50
            t5 c1 canceled
          c1: not open
        an option takes the same stop; gtc, so what is left rests at the band price
        t6 book NIFTY-24500-CE 120x150 | 121x75
        t7 trade NIFTY-24500-CE 75 @ 120 sell
        t8 c2 sell 225 NIFTY-24500-CE stop 115 then market gtc
            t8 c2 accepted P2
        t9 book NIFTY-24500-CE 114x75 112x75 100x750 | 116x75
        t10 trade NIFTY-24500-CE 75 @ 114 sell
            t10 c2 triggered at 115
            t10 c2 filled sell 75 NIFTY-24500-CE @ 114 taker, fee 0 INR, E3 P2, leaves 150
            t10 c2 filled sell 75 NIFTY-24500-CE @ 112 taker, fee 0 INR, E4 P2, leaves 75
          c2: sell 225 @ 110.4, filled 150, ahead 0
        "
    );
}

pub(crate) fn trail_fires() {
    let both = Fees {
        order: Capped {
            rate: Amount::lit("0.001"),
            cap: Amount::lit("5"),
        },
        ..fees()
    };
    let listing = Listing {
        fees: both,
        ..stock("SBIN")
    };
    let mut store = Store::new(8, 1);
    let mut d = Desk::new(&mut store, &[listing], config());
    d.up();
    d.feed("book SBIN 99.95x300 | 100x100");
    println!("fees: taker 0.1 % to buy, 0.2 % to sell, and 0.1 % per order, 5 at most");
    d.limit(1, Side::Buy, "100", "SBIN", "100");
    println!("held under a 5 % trail that becomes a limit 0.5 under its trigger");
    d.send(trail(
        2,
        Side::Sell,
        "100",
        "SBIN",
        pct("0.05"),
        within("0.5"),
    ));
    d.own(2);
    for line in [
        "trade SBIN 10 @ 100 buy",
        "trade SBIN 10 @ 104 buy",
        "trade SBIN 10 @ 103 sell",
        "trade SBIN 10 @ 110.5 buy",
    ] {
        d.feed(line);
        d.own(2);
    }
    println!("5 % under 110.5 is 104.975: 104.95 on the tick");
    d.feed("book SBIN 104.90x25 104.50x100 104.40x100 | 105x40");
    d.feed("trade SBIN 10 @ 104.9 sell");
    d.own(2);
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 99.95x300 | 100x100
        fees: taker 0.1 % to buy, 0.2 % to sell, and 0.1 % per order, 5 at most
        t3 c1 buy 100 SBIN limit 100 gtc
            t3 c1 accepted P1
            t3 c1 filled buy 100 SBIN @ 100 taker, fee 15 INR, E1 P1, leaves 0
        held under a 5 % trail that becomes a limit 0.5 under its trigger
        t4 c2 sell 100 SBIN trail 5 % step 0 then within 0.5 gtc
            t4 c2 accepted P2
          c2: sell 100 held, no trigger
        t5 trade SBIN 10 @ 100 buy
          c2: sell 100 held, trigger 95
        t6 trade SBIN 10 @ 104 buy
          c2: sell 100 held, trigger 98.8
        t7 trade SBIN 10 @ 103 sell
          c2: sell 100 held, trigger 98.8
        t8 trade SBIN 10 @ 110.5 buy
          c2: sell 100 held, trigger 104.95
        5 % under 110.5 is 104.975: 104.95 on the tick
        t9 book SBIN 104.90x25 104.50x100 104.40x100 | 105x40
        t10 trade SBIN 10 @ 104.9 sell
            t10 c2 triggered at 104.95
            t10 c2 filled sell 25 SBIN @ 104.9 taker, fee 7.8675 INR, E2 P2, leaves 75
            t10 c2 filled sell 75 SBIN @ 104.5 taker, fee 18.0525 INR, E3 P2, leaves 0
          c2: not open
        "
    );
}

pub(crate) fn stops_refused() {
    let mut store = Store::new(8, 1);
    let mut d = Desk::new(&mut store, &[stock("SBIN")], config());
    d.up();
    d.feed(BOOK);
    println!("refused before the venue: a basis other than the last trade, a trigger off");
    println!("the tick, post-only, a fraction of 1");
    let mark = OrderKind::Stop {
        trigger: Px::lit("99.5"),
        on: Basis::Mark,
        then: Then::Market,
    };
    d.send(Order {
        kind: mark,
        ..stop(1, Side::Sell, "10", "SBIN", "99.5", Then::Market)
    });
    let index = OrderKind::Trail {
        gap: pct("0.05"),
        step: Px::ZERO,
        on: Basis::Index,
        then: Then::Market,
    };
    d.send(Order {
        kind: index,
        ..stop(2, Side::Sell, "10", "SBIN", "99.5", Then::Market)
    });
    d.send(stop(3, Side::Sell, "10", "SBIN", "99.52", within("0.5")));
    d.send(Order {
        post_only: true,
        ..stop(4, Side::Sell, "10", "SBIN", "99.5", within("0.5"))
    });
    d.send(trail(5, Side::Sell, "10", "SBIN", pct("1"), within("0.5")));
    println!("no trade yet: held, and a trail has no trigger");
    d.send(stop(6, Side::Sell, "10", "SBIN", "99.5", within("0.5")));
    d.send(trail(
        7,
        Side::Sell,
        "10",
        "SBIN",
        pct("0.05"),
        within("0.5"),
    ));
    d.own(6);
    d.own(7);
    d.feed("trade SBIN 10 @ 100 sell");
    d.own(7);
    println!("refused by the venue: a trigger the last trade has reached, on either side,");
    println!("and a gap that leaves no trigger");
    d.send(stop(8, Side::Sell, "10", "SBIN", "100", within("0.5")));
    d.send(stop(9, Side::Buy, "10", "SBIN", "100", within("0.5")));
    let all = Gap::Amount(Px::lit("100"));
    d.send(trail(10, Side::Sell, "10", "SBIN", all, within("0.5")));
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 100x300 99.95x100 | 100.10x40 100.15x60 100.20x80
        refused before the venue: a basis other than the last trade, a trigger off
        the tick, post-only, a fraction of 1
        t3 c1 sell 10 SBIN stop 99.5 on mark then market gtc
            t3 c1 rejected: denied Unsupported
        t4 c2 sell 10 SBIN trail 5 % step 0 on index then market gtc
            t4 c2 rejected: denied Unsupported
        t5 c3 sell 10 SBIN stop 99.52 then within 0.5 gtc
            t5 c3 rejected: denied BadPx
        t6 c4 sell 10 SBIN stop 99.5 then within 0.5 gtc post-only
            t6 c4 rejected: denied BadPx
        t7 c5 sell 10 SBIN trail 100 % step 0 then within 0.5 gtc
            t7 c5 rejected: denied BadPx
        no trade yet: held, and a trail has no trigger
        t8 c6 sell 10 SBIN stop 99.5 then within 0.5 gtc
            t8 c6 accepted P1
        t9 c7 sell 10 SBIN trail 5 % step 0 then within 0.5 gtc
            t9 c7 accepted P2
          c6: sell 10 held, trigger 99.5
          c7: sell 10 held, no trigger
        t10 trade SBIN 10 @ 100 sell
          c7: sell 10 held, trigger 95
        refused by the venue: a trigger the last trade has reached, on either side,
        and a gap that leaves no trigger
        t11 c8 sell 10 SBIN stop 100 then within 0.5 gtc
            t11 c8 rejected: venue 10 through
        t12 c9 buy 10 SBIN stop 100 then within 0.5 gtc
            t12 c9 rejected: venue 10 through
        t13 c10 sell 10 SBIN trail 100 step 0 then within 0.5 gtc
            t13 c10 rejected: venue 11 bad gap
        "
    );
}

pub(crate) fn held_changes() {
    let mut store = Store::new(8, 1);
    let mut d = Desk::new(&mut store, &[stock("SBIN")], config());
    d.up();
    d.feed(BOOK);
    d.feed("trade SBIN 10 @ 100 sell");
    d.send(stop(1, Side::Sell, "10", "SBIN", "99.5", within("0.5")));
    d.send(trail(
        2,
        Side::Sell,
        "10",
        "SBIN",
        pct("0.05"),
        within("0.5"),
    ));
    println!("amend: a stop's trigger, tested like a new stop; a trail's quantity only");
    d.amend(1, Some("99.8"), None);
    d.amend(1, Some("100"), None);
    d.amend(2, Some("96"), None);
    d.amend(2, None, Some("20"));
    d.own(1);
    d.own(2);
    println!("a link drop clears the book and leaves them held");
    d.down();
    d.own(1);
    d.up();
    d.feed("book SBIN 99.80x300 99.75x100 | 99.90x40");
    d.feed("trade SBIN 5 @ 99.8 sell");
    println!("cancel and cancel all");
    d.send(stop(3, Side::Buy, "10", "SBIN", "101", Then::Market));
    d.cancel(2);
    d.own(2);
    d.cmd(Command::CancelAll { instrument: None });
    d.own(3);
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 100x300 99.95x100 | 100.10x40 100.15x60 100.20x80
        t3 trade SBIN 10 @ 100 sell
        t4 c1 sell 10 SBIN stop 99.5 then within 0.5 gtc
            t4 c1 accepted P1
        t5 c2 sell 10 SBIN trail 5 % step 0 then within 0.5 gtc
            t5 c2 accepted P2
        amend: a stop's trigger, tested like a new stop; a trail's quantity only
        t6 amend c1 px 99.8 qty -
            t6 c1 amended 10 @ 99.8
        t7 amend c1 px 100 qty -
            t7 c1 amend rejected: venue 10 through
        t8 amend c2 px 96 qty -
            t8 c2 amend rejected: denied Unsupported
        t9 amend c2 px - qty 20
            t9 c2 amended 20 @ 95
          c1: sell 10 held, trigger 99.8
          c2: sell 20 held, trigger 95
        a link drop clears the book and leaves them held
        t10 link down
            t10 down: link: lost
          c1: sell 10 held, trigger 99.8
        t11 link up
            t11 up
            t11 ready
        t12 book SBIN 99.80x300 99.75x100 | 99.90x40
        t13 trade SBIN 5 @ 99.8 sell
            t13 c1 triggered at 99.8
            t13 c1 filled sell 10 SBIN @ 99.8 taker, fee 1.996 INR, E1 P1, leaves 0
        cancel and cancel all
        t14 c3 buy 10 SBIN stop 101 then market gtc
            t14 c3 accepted P3
        t15 cancel c2
            t15 c2 canceled
          c2: not open
        t16 cancel all -
            t16 c3 canceled
          c3: not open
        "
    );
}

pub(crate) fn stop_delayed() {
    let listings = [stock("SBIN")];
    let slow = Config {
        latency: Span::milliseconds(3),
        ..config()
    };
    let mut store = Store::new(8, 1);
    let mut d = Desk::new(&mut store, &listings, slow);
    d.up();
    d.feed("book SBIN 99.85x50 99.80x100 | 99.95x40");
    d.feed("trade SBIN 10 @ 100 sell");
    println!("3 ms to the venue: the trade at t5 is there before the stop");
    d.send(stop(1, Side::Sell, "10", "SBIN", "99.9", within("0.2")));
    d.feed("trade SBIN 10 @ 99.85 sell");
    d.wait(3);
    d.tick();
    println!("once held, a stop fires in the same call as the trade");
    d.send(stop(2, Side::Sell, "10", "SBIN", "99.8", within("0.2")));
    d.wait(3);
    d.tick();
    d.feed("trade SBIN 10 @ 99.8 sell");
    let mut again = Store::new(8, 1);
    let mut fresh = Paper::new(Script::new(None), &mut again, &listings, slow).expect("paper");
    let mut out = Out::default();
    venue::replay(&mut fresh, d.tape.iter().map(|i| i.as_ref()), &mut out);
    println!(
        "{} inputs replayed, {} events, same as live: {}",
        d.tape.len(),
        out.events.len(),
        out.events == d.events
    );
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 99.85x50 99.80x100 | 99.95x40
        t3 trade SBIN 10 @ 100 sell
        3 ms to the venue: the trade at t5 is there before the stop
        t4 c1 sell 10 SBIN stop 99.9 then within 0.2 gtc
        t5 trade SBIN 10 @ 99.85 sell
        t9 tick
            t7 c1 rejected: venue 10 through
        once held, a stop fires in the same call as the trade
        t10 c2 sell 10 SBIN stop 99.8 then within 0.2 gtc
        t14 tick
            t13 c2 accepted P1
        t15 trade SBIN 10 @ 99.8 sell
            t15 c2 triggered at 99.8
            t15 c2 filled sell 10 SBIN @ 99.85 taker, fee 1.997 INR, E1 P1, leaves 0
        9 inputs replayed, 10 events, same as live: true
        "
    );
}
