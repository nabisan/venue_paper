# Instruments added during a run

- STATUS: OPEN
- PRIORITY: 80
- TAGS:

Paper::new takes its listings once and Store is sized for them. A strategy
that picks an option when a signal comes needs it listed then: add a listing
during a run (book, lane, fees) and drop it when its orders are done, with
memory bounded. Design first.

Goes with venue_upstox task 20261210-400005, which asks the feed for that
instrument's book.
