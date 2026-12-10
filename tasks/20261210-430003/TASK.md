# Run on recorded option books

- STATUS: OPEN
- PRIORITY: 80
- TAGS:

Wrap venue_upstox::Feed and replay a recorded session of option books with a
fixed list of orders; the transcript goes in tests/. Needs a recording, and
venue_upstox emitting MarketEvent::Trade: until then a resting order fills
only when the book comes to its price.
