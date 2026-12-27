# Architecture

```mermaid
flowchart LR
    toml["Market<br/>quotes in a file"] --> instrument["Payments<br/>instrument.rs"]
    conventions["Conventions<br/>conventions.toml"] --> instrument
    calendar["Calendars<br/>calendar.rs"] --> instrument
    instrument --> market["All curves at once<br/>market.rs"]
    curve["Shape between nodes<br/>curve.rs"] --> market
    market --> book["Book: value, risk, hedge<br/>book.rs"]
    bond["Bonds<br/>bond.rs"] --> book
    csv["Monthly rates<br/>sweden.csv"] --> history["Leaving a mortgage<br/>history.rs"]
    mortgage["The two rules<br/>mortgage.rs"] --> history
    book --> cli["Command line<br/>main.rs"]
    history --> cli
    book --> python["Python<br/>python/src/lib.rs"]
    history --> wasm["WebAssembly<br/>wasm.rs"]
    book --> wasm
    wasm --> page["Page in the browser<br/>web"]
```

| File | What it does |
| --- | --- |
| `src/calendar.rs` | Bank holidays of Sweden, Norway, Denmark and the euro area, day counts, schedules |
| `src/instrument.rs` | Reads names such as `SEK STIBOR-3M 5Y`, and writes each instrument as a list of payments |
| `src/market.rs` | Finds the curves that agree with all quotes, and values swaps with their risk |
| `src/curve.rs` | Discount factors between the nodes |
| `src/real.rs` | Numbers that carry their derivatives |
| `src/bond.rs` | Swedish bonds from a yield or a price, spreads over swaps, floating rate notes |
| `src/book.rs` | Many positions, their risk together and the trades that cancel it |
| `src/mortgage.rs`, `src/history.rs` | [The two rules](mortgages.md) for leaving a mortgage, and the monthly rates they need |
| `src/view.rs` | Curves as points for charts |

## Decisions

### An instrument is a list of payments

A swap, a forward rate agreement, a basis swap and a currency swap differ only in their payments. Each payment has a day, a
known amount, and maybe an amount that grows with a curve. Prices are sums over that list. So the solver, the risk and the
hedge have no case for any kind of instrument, and a new one is a few lines in `instrument.rs`.

### All curves are solved at once

A swap on STIBOR is discounted with SWESTR. A SWESTR curve may be known only from a basis swap against STIBOR. A krona curve
for foreign collateral needs the euro curve. Solving one curve after the other needs an order, and here there may be none.

So the unknowns are the logarithms of all discount factors on all nodes of all curves, one for each quote, and one system of
equations says that the fair rate of every instrument is its quote. Newton's method solves it in a few steps from flat
curves. Contradicting quotes, such as two that end on the same day, are refused with their names.

### Derivatives come with the price

Every pricing function works for any `Real`: a plain number, or a number with its slopes. With slopes, one valuation gives
the derivative in every discount factor. The solver needs exactly those derivatives, so it uses the same functions.

The change with a *quote* needs one step more. At the solution, the fair rates $F(x)$ of all instruments are the quotes $q$,
where $x$ are the logarithms of the discount factors. So

$$\frac{\partial V}{\partial q} = \frac{\partial V}{\partial x}\left(\frac{\partial F}{\partial x}\right)^{-1}$$

The inverse is left over from the last step of the solver, so no curve is built again. A test does build them again, with
each quote moved, to compare.

### Two shapes

Between two nodes, the overnight rate is constant (`steps`) or moves smoothly (`smooth`, a natural cubic spline on the
logarithms of the discount factors). Steps keep the effect of a quote next to it. Smooth curves have no jumps, but a quote
moves its neighbors too. The page switches between them, so the difference is visible.

### The browser runs the engine

The engine is compiled to WebAssembly, about 260 kB compressed. The page needs no server, what a user types stays in the
browser, and any host of plain files can serve it. It answers after every key.

## How it is tested

| Question | Answer |
| --- | --- |
| Are the days right? | Every day from 1995 to 2069 in four calendars, and the payments of 1,600 swaps, are the same as in QuantLib |
| Are the curves right? | QuantLib solves 96 generated markets in four currencies with both shapes. Discount factors differ by less than $10^{-10}$, and swaps of up to 100 million by less than 0.01 |
| Is the risk right? | Each quote is moved and the curves are built again. Hedges leave no risk |
| Are bonds right? | 500 generated bonds and their spreads against QuantLib, and the National Debt Office's own [example](https://www.riksgalden.se/globalassets/dokument_eng/debt/calculation/nominal-bonds-2023.pdf) to the krona |
| Is compounding right? | All 6,429 averages of SWESTR since 2021 and its index on 1,337 days come out as the Riksbank published them, to the last digit |
| Are the mortgage rules right? | Finansinspektionen's [table](mortgages.md#compared-with-published-examples) for the old rule, within 1% |
| Are mistakes explained? | Wrong files with the message that they must give |

## Limits

- A bond that is sold shortly before a coupon has no special case: the buyer always gets the next coupon.
- Forward rate agreements are valued as if they paid at the end of their period.
- Curves for currencies other than kronor work in the files and in Python, and the page shows Sweden.
- The conventions for swaps in Danish kroner and in euro come from descriptions in papers of banks and brokers, not from a
  rule book. The Swedish and Norwegian ones do.
- No options yet.
