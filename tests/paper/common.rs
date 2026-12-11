use std::fmt::Write as _;

use book::Depth;
use matcher::Queue;
use time_ns::{Span, Time};
use venue::budget::Budget;
use venue::{
    Adapter, Address, Amend, Amount, Basis, Caps, Chan, ClientOrderId, Close, Command, Event,
    Flags, Frame, Gap, InputRef, Instrument, InstrumentId, InstrumentKind, Kinds, Level, Link,
    Liquidity, Margin, MarketEvent, Order, OrderEvent, OrderKind, Out, Px, Qty, Reject, Reply,
    Right, Sep, SessionEvent, Side, Stream, SubKey, Symbol, Then, Tif, TradeId, Ts, Value, VenueId,
    Why,
};
use venue_paper::{Capped, Config, Fees, Listing, Paper, Rates, Store};

const START: i64 = 1_800_000_000_000_000_000;

pub(crate) const FEED: Chan = Chan(0);

const CHANNELS: [Chan; 1] = [FEED];

pub(crate) fn at(ms: i64) -> Time {
    Time::from_unix_ns(START + ms * 1_000_000)
}

fn ms(t: Time) -> i64 {
    (t.unix_ns() - START) / 1_000_000
}

fn sym(s: &str) -> Symbol {
    Symbol::new(s).expect("symbol")
}

pub(crate) fn id(s: &str) -> InstrumentId {
    InstrumentId {
        venue: VenueId(7),
        symbol: sym(s),
    }
}

pub(crate) fn n(x: impl std::fmt::Display) -> String {
    let s = x.to_string();
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        s
    }
}

pub(crate) fn fees() -> Fees {
    Fees {
        maker: Rates {
            buy: Amount::lit("0.0005"),
            sell: Amount::lit("-0.0001"),
        },
        taker: Rates {
            buy: Amount::lit("0.001"),
            sell: Amount::lit("0.002"),
        },
        order: Capped::ZERO,
    }
}

pub(crate) fn stock(s: &str) -> Listing {
    Listing {
        instrument: Instrument {
            id: id(s),
            kind: InstrumentKind::Spot,
            tick: Px::lit("0.05"),
            lot: Qty::lit("1"),
            min_qty: Qty::lit("1"),
            value: Value::Linear(Amount::lit("1")),
            margin: Margin::Premium,
            base: sym(s),
            quote: sym("INR"),
            settle: sym("INR"),
            expiry: None,
        },
        depth: Depth::Top(5),
        span: 4096,
        fees: fees(),
    }
}

pub(crate) fn option(s: &str) -> Listing {
    Listing {
        instrument: Instrument {
            id: id(s),
            kind: InstrumentKind::Option {
                strike: Px::lit("24500"),
                right: Right::Call,
            },
            tick: Px::lit("0.05"),
            lot: Qty::lit("75"),
            min_qty: Qty::lit("75"),
            value: Value::Linear(Amount::lit("1")),
            margin: Margin::Premium,
            base: sym("NIFTY"),
            quote: sym("INR"),
            settle: sym("INR"),
            expiry: Some(at(86_400_000)),
        },
        depth: Depth::Full,
        span: 4096,
        fees: Fees::ZERO,
    }
}

pub(crate) fn config() -> Config {
    Config {
        queue: Queue::Behind,
        latency: Span::ZERO,
        protection: Amount::lit("0.03"),
        ack_timeout: Span::seconds(2),
        budget: Budget::unlimited(),
    }
}

#[derive(Debug)]
pub(crate) struct Script {
    seq: u64,
    beat: Option<Time>,
}

impl Script {
    pub(crate) fn new(beat: Option<Time>) -> Script {
        Script { seq: 0, beat }
    }

    fn side(levels: &mut Vec<Level>, side: Side, words: &[&str]) {
        for w in words {
            let (px, qty) = w.split_once('x').expect("px x qty");
            levels.push(Level {
                side,
                px: Px::lit(px),
                qty: Qty::lit(qty),
            });
        }
    }

    fn line(&mut self, now: Time, line: &str, out: &mut Out) {
        let words: Vec<&str> = line.split_whitespace().collect();
        let instrument = id(words[1]);
        let ts = Ts::local(now);
        self.seq += 1;
        let e = match words[0] {
            "book" | "delta" => {
                let bar = words.iter().position(|w| *w == "|").expect("bar");
                let mut levels = Vec::new();
                Script::side(&mut levels, Side::Buy, &words[2..bar]);
                Script::side(&mut levels, Side::Sell, &words[bar + 1..]);
                MarketEvent::Book {
                    instrument,
                    seq: self.seq,
                    snapshot: words[0] == "book",
                    levels,
                    ts,
                }
            }
            "trade" => MarketEvent::Trade {
                instrument,
                id: TradeId::new(&format!("T{}", self.seq)).expect("id"),
                qty: Qty::lit(words[2]),
                px: Px::lit(words[4]),
                aggressor: match words[5] {
                    "buy" => Some(Side::Buy),
                    "sell" => Some(Side::Sell),
                    _ => None,
                },
                ts,
            },
            "gap" => MarketEvent::Gap {
                key: SubKey {
                    instrument,
                    stream: Stream::Book { depth: 5 },
                },
                ts,
            },
            other => panic!("script: {other}"),
        };
        out.emit(Event::Market(e));
    }
}

impl Adapter for Script {
    fn caps(&self) -> Caps {
        Caps {
            kinds: Kinds {
                market: false,
                ioc: false,
                fok: false,
                stop: false,
                trail: false,
            },
            flags: Flags {
                post_only: false,
                reduce_only: false,
            },
            amend: Amend::No,
            address: Address::VenueIdOnly,
            cancel_all: false,
            sep: Sep::Dash,
        }
    }

    fn channels(&self) -> &[Chan] {
        &CHANNELS
    }

    fn command(&mut self, _: Time, cmd: Command, out: &mut Out) {
        match cmd {
            Command::Subscribe(k) => out.frames.text(FEED, |b| {
                write!(b, "sub {}", k.instrument).expect("String write");
            }),
            Command::Unsubscribe(k) => out.frames.text(FEED, |b| {
                write!(b, "unsub {}", k.instrument).expect("String write");
            }),
            Command::Snapshot => out.frames.text(FEED, |b| b.push_str("snapshot")),
            _ => {}
        }
    }

    fn frame(&mut self, now: Time, _: Chan, f: Frame<'_>, out: &mut Out) {
        if let Frame::Text(line) = f {
            self.line(now, line, out);
        }
    }

    fn link(&mut self, now: Time, _: Chan, link: &Link, out: &mut Out) {
        let ts = Ts::local(now);
        match link {
            Link::Up => {
                out.emit(Event::Session(SessionEvent::Up { ts }));
                out.emit(Event::Session(SessionEvent::Ready { ts }));
            }
            Link::Down { why } => out.emit(Event::Session(SessionEvent::Down {
                why: Why::Link(why.clone()),
                ts,
            })),
        }
    }

    fn reply(&mut self, _: Time, _: u64, _: Reply<'_>, _: &mut Out) {}

    fn tick(&mut self, now: Time, out: &mut Out) {
        if self.beat.is_some_and(|b| b <= now) {
            self.beat = None;
            out.frames.text(FEED, |b| b.push_str("ping"));
        }
    }

    fn deadline(&self) -> Option<Time> {
        self.beat
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Input {
    Command(Time, Command),
    Frame(Time, String),
    Link(Time, Link),
    Tick(Time),
}

impl Input {
    pub(crate) fn as_ref(&self) -> InputRef<'_> {
        match self {
            Input::Command(at, cmd) => InputRef::Command { at: *at, cmd: *cmd },
            Input::Frame(at, line) => InputRef::Frame {
                at: *at,
                chan: FEED,
                frame: Frame::Text(line),
            },
            Input::Link(at, link) => InputRef::Link {
                at: *at,
                chan: FEED,
                link: link.clone(),
            },
            Input::Tick(at) => InputRef::Tick { at: *at },
        }
    }
}

fn reason(r: &Reject) -> String {
    match r {
        Reject::Venue { code, text } => format!("venue {code} {text}"),
        Reject::Denied(d) => format!("denied {d:?}"),
        Reject::Lost => "lost".to_owned(),
    }
}

fn order(e: &OrderEvent) -> (Ts, String) {
    match e {
        OrderEvent::Accepted { coid, voi, ts } => (
            *ts,
            format!(
                "{coid} accepted {}",
                voi.map_or("-".to_owned(), |v| v.to_string())
            ),
        ),
        OrderEvent::Rejected {
            coid,
            reason: r,
            ts,
        } => (*ts, format!("{coid} rejected: {}", reason(r))),
        OrderEvent::Unknown { coid, ts } => (*ts, format!("{coid} unknown")),
        OrderEvent::Filled { coid, fill, leaves } => (
            fill.ts,
            format!(
                "{coid} filled {} {} {} @ {} {}, fee {} {}, {} {}, leaves {}",
                fill.side,
                n(fill.qty),
                fill.instrument,
                n(fill.px),
                match fill.liquidity {
                    Liquidity::Maker => "maker",
                    Liquidity::Taker => "taker",
                },
                n(fill.fee),
                fill.fee_asset,
                fill.exec,
                fill.voi.map_or("-".to_owned(), |v| v.to_string()),
                n(leaves)
            ),
        ),
        OrderEvent::Amended { coid, px, qty, ts } => {
            (*ts, format!("{coid} amended {} @ {}", n(qty), n(px)))
        }
        OrderEvent::AmendRejected {
            coid,
            reason: r,
            ts,
        } => (*ts, format!("{coid} amend rejected: {}", reason(r))),
        OrderEvent::Canceled { coid, ts } => (*ts, format!("{coid} canceled")),
        OrderEvent::Expired { coid, ts } => (*ts, format!("{coid} expired")),
        OrderEvent::CancelRejected {
            coid,
            reason: r,
            ts,
        } => (*ts, format!("{coid} cancel rejected: {}", reason(r))),
        OrderEvent::Triggered { coid, trigger, ts } => {
            (*ts, format!("{coid} triggered at {}", n(trigger)))
        }
    }
}

fn event(e: &Event, market: bool) -> Option<String> {
    let (ts, text) = match e {
        Event::Order(o) => order(o),
        Event::Session(SessionEvent::Up { ts }) => (*ts, "up".to_owned()),
        Event::Session(SessionEvent::Ready { ts }) => (*ts, "ready".to_owned()),
        Event::Session(SessionEvent::Down { why, ts }) => (*ts, format!("down: {why}")),
        Event::Market(MarketEvent::Book {
            instrument,
            snapshot,
            levels,
            ts,
            ..
        }) if market => (
            *ts,
            format!(
                "{} {instrument}, {} levels",
                if *snapshot { "book" } else { "delta" },
                levels.len()
            ),
        ),
        Event::Market(MarketEvent::Trade {
            instrument,
            px,
            qty,
            ts,
            ..
        }) if market => (*ts, format!("trade {instrument} {} @ {}", n(qty), n(px))),
        Event::Market(MarketEvent::Gap { key, ts }) if market => {
            (*ts, format!("gap {}", key.instrument))
        }
        _ => return None,
    };
    Some(format!("t{} {text}", ms(ts.recv)))
}

fn basis(b: Basis) -> &'static str {
    match b {
        Basis::Last => "",
        Basis::Mark => " on mark",
        Basis::Index => " on index",
    }
}

fn then(t: Then) -> String {
    match t {
        Then::Market => "then market".to_owned(),
        Then::Within(d) => format!("then within {}", n(d)),
    }
}

fn gap(g: Gap) -> String {
    match g {
        Gap::Amount(a) => n(a),
        Gap::Fraction(f) => format!("{} %", n(f * 100)),
    }
}

fn command(cmd: &Command) -> String {
    match cmd {
        Command::Submit(o) => format!(
            "{} {} {} {} {} {}{}{}",
            o.coid,
            o.side,
            n(o.qty),
            o.instrument,
            match o.kind {
                OrderKind::Limit(px) => format!("limit {}", n(px)),
                OrderKind::Market => "market".to_owned(),
                OrderKind::Stop {
                    trigger,
                    on,
                    then: t,
                } => format!("stop {}{} {}", n(trigger), basis(on), then(t)),
                OrderKind::Trail {
                    gap: g,
                    step,
                    on,
                    then: t,
                } => format!("trail {} step {}{} {}", gap(g), n(step), basis(on), then(t)),
            },
            match o.tif {
                Tif::Gtc => "gtc",
                Tif::Ioc => "ioc",
                Tif::Fok => "fok",
            },
            if o.post_only { " post-only" } else { "" },
            if o.reduce_only { " reduce-only" } else { "" }
        ),
        Command::Amend { coid, px, qty } => format!(
            "amend {coid} px {} qty {}",
            px.map_or("-".to_owned(), n),
            qty.map_or("-".to_owned(), n)
        ),
        Command::Cancel { coid } => format!("cancel {coid}"),
        Command::CancelAll { instrument } => format!(
            "cancel all {}",
            instrument.map_or("-".to_owned(), |i| i.to_string())
        ),
        Command::Subscribe(k) => format!("subscribe {}", k.instrument),
        Command::Unsubscribe(k) => format!("unsubscribe {}", k.instrument),
        Command::Snapshot => "snapshot".to_owned(),
    }
}

pub(crate) struct Desk<'a> {
    pub(crate) paper: Paper<'a, Script>,
    pub(crate) tape: Vec<Input>,
    pub(crate) events: Vec<Event>,
    pub(crate) market: bool,
    out: Out,
    ms: i64,
}

impl<'a> Desk<'a> {
    pub(crate) fn new(store: &'a mut Store, listings: &[Listing], config: Config) -> Desk<'a> {
        Desk::with(Script::new(None), store, listings, config)
    }

    pub(crate) fn with(
        script: Script,
        store: &'a mut Store,
        listings: &[Listing],
        config: Config,
    ) -> Desk<'a> {
        Desk {
            paper: Paper::new(script, store, listings, config).expect("paper"),
            tape: Vec::new(),
            events: Vec::new(),
            market: false,
            out: Out::default(),
            ms: 0,
        }
    }

    pub(crate) fn wait(&mut self, ms: i64) {
        self.ms += ms;
    }

    fn step(&mut self, make: impl FnOnce(Time) -> Input) {
        self.ms += 1;
        let input = make(at(self.ms));
        self.paper.input(&input.as_ref(), &mut self.out);
        self.tape.push(input);
        for e in &self.out.events {
            if let Some(line) = event(e, self.market) {
                println!("    {line}");
            }
        }
        for (chan, f) in self.out.frames.iter() {
            if let Frame::Text(s) = f {
                println!("    -> {chan}: {s}");
            }
        }
        for c in &self.out.close {
            match c {
                Close::Chan(chan, why) => println!("    close {chan}: {why}"),
                Close::All(why) => println!("    close all: {why}"),
            }
        }
        self.events.append(&mut self.out.events);
        self.out.clear();
    }

    pub(crate) fn up(&mut self) {
        println!("t{} link up", self.ms + 1);
        self.step(|t| Input::Link(t, Link::Up));
    }

    pub(crate) fn down(&mut self) {
        println!("t{} link down", self.ms + 1);
        self.step(|t| {
            Input::Link(
                t,
                Link::Down {
                    why: "lost".to_owned(),
                },
            )
        });
    }

    pub(crate) fn feed(&mut self, line: &str) {
        println!("t{} {line}", self.ms + 1);
        self.step(|t| Input::Frame(t, line.to_owned()));
    }

    pub(crate) fn tick(&mut self) {
        println!("t{} tick", self.ms + 1);
        self.step(Input::Tick);
    }

    pub(crate) fn cmd(&mut self, cmd: Command) {
        println!("t{} {}", self.ms + 1, command(&cmd));
        self.step(|t| Input::Command(t, cmd));
    }

    pub(crate) fn send(&mut self, o: Order) {
        self.cmd(Command::Submit(o));
    }

    pub(crate) fn limit(&mut self, coid: u64, side: Side, qty: &str, s: &str, px: &str) {
        self.send(limit(coid, side, qty, s, px));
    }

    pub(crate) fn amend(&mut self, coid: u64, px: Option<&str>, qty: Option<&str>) {
        self.cmd(Command::Amend {
            coid: ClientOrderId(coid),
            px: px.map(Px::lit),
            qty: qty.map(Qty::lit),
        });
    }

    pub(crate) fn cancel(&mut self, coid: u64) {
        self.cmd(Command::Cancel {
            coid: ClientOrderId(coid),
        });
    }

    pub(crate) fn own(&self, coid: u64) {
        match self.paper.open(ClientOrderId(coid)) {
            Some(o) if o.px.is_zero() => println!(
                "  c{coid}: {} {} held, {}",
                o.side,
                n(o.qty),
                o.trigger
                    .map_or("no trigger".to_owned(), |t| format!("trigger {}", n(t)))
            ),
            Some(o) => println!(
                "  c{coid}: {} {} @ {}, filled {}, ahead {}",
                o.side,
                n(o.qty),
                n(o.px),
                n(o.filled),
                o.ahead.map_or("unknown".to_owned(), n)
            ),
            None => println!("  c{coid}: not open"),
        }
    }

    pub(crate) fn deadline(&self) {
        println!(
            "  deadline {}",
            self.paper
                .deadline()
                .map_or("-".to_owned(), |t| format!("t{}", ms(t)))
        );
    }
}

pub(crate) fn limit(coid: u64, side: Side, qty: &str, s: &str, px: &str) -> Order {
    Order {
        coid: ClientOrderId(coid),
        instrument: id(s),
        side,
        qty: Qty::lit(qty),
        kind: OrderKind::Limit(Px::lit(px)),
        tif: Tif::Gtc,
        post_only: false,
        reduce_only: false,
    }
}

pub(crate) fn market(coid: u64, side: Side, qty: &str, s: &str, tif: Tif) -> Order {
    Order {
        kind: OrderKind::Market,
        tif,
        ..limit(coid, side, qty, s, "0")
    }
}

pub(crate) fn within(d: &str) -> Then {
    Then::Within(Px::lit(d))
}

pub(crate) fn pct(f: &str) -> Gap {
    Gap::Fraction(Px::lit(f))
}

pub(crate) fn stop(coid: u64, side: Side, qty: &str, s: &str, trigger: &str, then: Then) -> Order {
    Order {
        kind: OrderKind::Stop {
            trigger: Px::lit(trigger),
            on: Basis::Last,
            then,
        },
        ..limit(coid, side, qty, s, "0")
    }
}

pub(crate) fn trail(coid: u64, side: Side, qty: &str, s: &str, gap: Gap, then: Then) -> Order {
    Order {
        kind: OrderKind::Trail {
            gap,
            step: Px::ZERO,
            on: Basis::Last,
            then,
        },
        ..limit(coid, side, qty, s, "0")
    }
}
