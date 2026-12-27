# Contributing to nordrates

Swedish and Nordic interest rates: curves, swaps, bonds and the cost of leaving a mortgage. Rust engine in `src`, Python
package in `python`, React page in `web`, public numbers in `data`. The page runs the engine in the browser, so there is no
server. Read `docs/architecture.md` before changing how curves are solved, and `docs/mortgages.md` before changing a rule.

## Commands

```sh
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test
cargo run -- price examples/sweden.toml examples/book.toml

# The comparison with QuantLib. Install again after every change in src or python.
python3 -m venv .venv && .venv/bin/pip install './python[test]'
.venv/bin/python -m pytest python/tests

# The page. The wasm-bindgen program must have the same version as the library.
cargo install wasm-bindgen-cli --locked --version "$(cargo pkgid wasm-bindgen | cut -d@ -f2)"
cd web && npm ci && npm run engine             # again after every change in src
npm run dev
npm run lint && npm test && npm run build
```

## Terms

- **Quote**: a rate that the market agrees on for an instrument, such as `SEK STIBOR-3M 5Y`.
- **Curve**: what one krona on a later day is worth today, called its **discount factor**. Each rate has its own curve.
- **Node**: a day on which a quote ends. Between nodes a curve follows its **shape**: smooth or steps.
- **Fair rate**: the fixed rate at which a swap is worth nothing.
- **Risk**: the change in value when one quote rises by 0.01%, called a basis point or bp.
- **Slope**: a derivative that travels with a number, in `real.rs`.
- **Asset swap spread**: what a bond pays over STIBOR when its coupons are swapped away.
- **Covered bond**: a bond of a bank that is backed by mortgages.

## Rules

- A convention of a market lives in `data/conventions.toml`, and QuantLib has to agree with it in a test.
- Prices are written once, for any `Real`. Never add a second formula for a derivative.
- New instruments become a list of payments in `instrument.rs`. The solver and the risk then work without changes.
- QuantLib is only a test tool, and no code comes from it.
- Data comes from public sources only, with the address and the terms in `data/README.md`. Assumptions are named as such.
