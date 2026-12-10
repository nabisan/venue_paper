## Unreleased

## Release v0.1.0

- `Paper`: an `Adapter` around a feed adapter. Market data passes through
  and keeps a book per listing; orders go through `venue::orders` and are
  filled by `matcher`.
- Snapshot and delta books, trades, gaps and session loss from the feed.
- `Config`: queue model, latency to the venue, market-order protection, ack
  timeout, order budget.
- `Fees`: maker and taker rates per side on the value of a fill.
- `Store`: the order memory, kept by the caller.
