## Unreleased

## Release v0.3.0

- Stops and trailing stops: `Kinds.stop` and `Kinds.trail` are true.
  `OrderKind::Stop` and `OrderKind::Trail` are held by the engine and fire
  on a trade from the feed; a book change alone fires nothing. A fired order
  runs as a limit (`Then::Within`) or as a market order (`Then::Market`,
  with the band of a market order taken when the stop arrives), under its
  own Tif, and pays fees like any other order.
- `OrderEvent::Triggered` when a held order fires, before its first fill.
- A basis other than `Basis::Last` is refused with `Deny::Unsupported`.
- Two new venue reject codes: 10 `through`, a trigger the last trade has
  already reached, on submit or amend; 11 `bad gap`, a trail whose gap
  leaves no trigger.
- Amend of a held stop moves its trigger; a held trail takes a new quantity
  only. `Paper::open` shows a held order with price 0 and its trigger.
- Depend on matcher v0.2.0.

## Release v0.2.1

- Depend on venue v0.4.0, matcher v0.1.1 and book v0.1.1. The caps say
  `stop: false` and `trail: false`, so a stop or a trail is refused with
  `Deny::Unsupported` until the engine holds them.

## Release v0.2.0

- `Fees.order: Capped`: a part of the fee charged per order,
  `min(rate × value filled so far, cap)`. Each fill pays the growth of that
  charge, so the fills of one order pay the cap once. A flat charge is a
  large rate with the charge as the cap. `Fees` has a new field; build it
  from `Fees::ZERO`.
- `Error::Capped`: a negative rate or cap is refused at `Paper::new`.

## Release v0.1.0

- `Paper`: an `Adapter` around a feed adapter. Market data passes through
  and keeps a book per listing; orders go through `venue::orders` and are
  filled by `matcher`.
- Snapshot and delta books, trades, gaps and session loss from the feed.
- `Config`: queue model, latency to the venue, market-order protection, ack
  timeout, order budget.
- `Fees`: maker and taker rates per side on the value of a fill.
- `Store`: the order memory, kept by the caller.
