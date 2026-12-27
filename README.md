<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.svg">
    <img src="docs/images/logo.svg" alt="nordrates" height="72">
  </picture>
</p>

<h3 align="center">What it costs to leave a Swedish mortgage early, and the swap market that decides it.</h3>

<p align="center">
  <a href="https://github.com/cesarsotovalero/nordrates/actions/workflows/ci.yml"><img src="https://github.com/cesarsotovalero/nordrates/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/markets%20compared%20with%20QuantLib-96-0b6b45" alt="96 markets compared with QuantLib">
  <img src="https://img.shields.io/badge/SWESTR%20averages%20reproduced-6%2C429-0b6b45" alt="6,429 published averages of SWESTR reproduced">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-0b6b45" alt="MIT licence"></a>
</p>

<p align="center">
  <a href="https://www.cesarsotovalero.net/nordrates/"><b>Try it in the browser</b></a> &nbsp;|&nbsp;
  <a href="#quick-start">Quick start</a> &nbsp;|&nbsp;
  <a href="docs/mortgages.md">The two rules</a> &nbsp;|&nbsp;
  <a href="docs/architecture.md">Architecture</a>
</p>

Since July 2025, what a Swedish bank may ask from someone who leaves a fixed mortgage early follows the swap market.
nordrates calculates it with real rates. Under it is a complete engine for that market: swap curves, bonds, and the risk of
a whole portfolio, in Rust, in Python and in your browser.

![The page for a loan of 3 million kronor at 3.91%, fixed for five years in October 2023 and left in November 2026. The bank may ask for about 300 kronor under the old rule, which applies, and for 34,000 under the new one. A chart shows both for every month](docs/images/page.png)

Someone fixed the rate of 3 million kronor for five years in October 2023, at 3.91%, the
[average of Swedbank](https://www.swedbank.se/privat/boende-och-bolan/bolanerantor/historiska-genomsnittsrantor.html) in that
month. What may the bank ask if the loan is paid back early?

| | End of November 2026 | At its highest, end of September 2024 |
| --- | ---: | ---: |
| **Old rule**, which applies to this loan | 300 kronor | 76,000 kronor |
| **New rule**, for rates fixed since July 2025 | 34,000 kronor | 161,000 kronor |

The new rule would cost this customer more in every month so far. It ignores the customer's own rate and looks only at how far
swap rates fell, so it is cheaper only for loans with a high margin over the swap rate.
From October 2023 to November 2026, the average five-year loan of Swedbank had one in
[1 month of 38](docs/mortgages.md#which-rule-costs-more).

## The market behind it

The same engine builds the curves from quotes, and says what moves a portfolio of bonds and swaps, and which trades would
cancel it.

![The risk of the example book: what it gains or loses when each quote rises by 0.01%, and the trade that cancels it](docs/images/book.png)

This made-up book holds 1.3 billion kronor of real covered and government bonds. When all swap rates rise by 0.01%, the bonds
lose 596,000 kronor, and two swaps in the book win back 345,000. Most of what is left sits at 10 years. The last rows show a
risk that these swaps don't cover: the gap between STIBOR, on which they pay, and SWESTR, which values the bonds.

## Why trust it

| Question | How it is tested, on every change |
| --- | --- |
| Are the curves right? | [QuantLib](https://www.quantlib.org) solves 96 generated markets in four currencies and reaches the same discount factors, to ten digits |
| Are dates and payments right? | Bank holidays of four markets for 75 years, and the payments of 1,600 swaps, are the same as in QuantLib |
| Is compounding right? | All 6,429 averages of the Swedish overnight rate that the Riksbank has published come out to the last digit |
| Are bonds right? | 500 generated bonds against QuantLib, and the National Debt Office's [own example](https://www.riksgalden.se/globalassets/dokument_eng/debt/calculation/nominal-bonds-2023.pdf) to the krona |
| Are the mortgage rules right? | The [table](docs/mortgages.md#compared-with-published-examples) of the Swedish supervisor for the old rule, within 1% |
| Is the risk right? | Every quote is moved and all curves are built again. A hedge leaves no risk |

## What you can use it for

- **Decide about your mortgage.** What it costs to leave now, in a year, or if rates fall by a point.
- **Compare the two rules** for any loan since 2016.
- **Value bonds and swaps** in kronor, with yields, spreads over swaps, and the risk to every quote.
- **Find a hedge.** The amounts of each swap that take the risk away.
- **Learn how curves work.** Change a quote, or switch between smooth curves and steps, and watch the forward rates.
- **Build on it.** Quotes in, numbers out, in a few lines of Python. Norway, Denmark and the euro have their conventions too.

## Quick start

### In the browser

Open the [page](https://www.cesarsotovalero.net/nordrates/). There is nothing to install and no server, so what you type
stays in your browser.

### On the command line

You need [Rust](https://rustup.rs) 1.100.

```sh
cargo install --git https://github.com/cesarsotovalero/nordrates
nordrates mortgage --amount 3000000 --rate 3.91 --from 2023-10-31 --until 2028-10-31 --leave 2026-11-30
```

| Command | What you get |
| --- | --- |
| `nordrates mortgage …` | What a bank may ask under both rules. With `--change -1`, if rates fall by one point after the last published month |
| `nordrates example market > my.toml` | The quotes of the example, to change |
| `nordrates example book > book.toml` | A book of bonds and swaps, to change |
| `nordrates curves my.toml` | Discount factors, zero rates and forward rates |
| `nordrates price my.toml book.toml` | Value, spreads, risk and hedge. With `--json`, everything for other programs |

### In Python

You need Rust here too, because there is no ready package yet.

```sh
pip install "git+https://github.com/cesarsotovalero/nordrates#subdirectory=python"
```

```python
from nordrates import Market

market = Market("""
date = "2026-11-30"

[quotes]
"SEK SWESTR 3M" = 2.156
"SEK STIBOR-3M 2Y" = 2.791
"SEK STIBOR-3M 5Y" = 2.907
"SEK STIBOR-3M 10Y" = 3.067
"SEK STIBOR-3M/SWESTR 10Y" = 22
""")

# Receive 2.5% on 100 million kronor for five years.
result = market.value({"instrument": "SEK STIBOR-3M 5Y", "rate": 2.5, "amount": 100_000_000})
risk = dict(zip(market.quotes, result["risk"]))

round(market.fair_rate("SEK STIBOR-3M 7Y"), 3)  # 2.983
round(result["value"])  # -1890736
round(risk["SEK STIBOR-3M 5Y"])  # -46455
```

The last line is what the swap loses when that quote rises by 0.01%. A mistake is explained: `SEK STIBOR-3M 5Y = 290.7 is neither a percentage nor, for a basis swap, hundredths of one`.

To run the page on your computer, see [Contributing](CONTRIBUTING.md#commands).

## How it works

### The cost of leaving

```mermaid
flowchart LR
    then["Swap rate when<br/>the rate was fixed"] --> new["New rule<br/>since July 2025"]
    now["Swap rate today, for<br/>the time that is left"] --> new
    own["The customer's<br/>own rate"] --> old["Old rule"]
    covered["Covered bonds today,<br/>plus one point"] --> old
    new --> answer["What the bank<br/>may ask"]
    old --> answer
```

The bank took a long rate with you. If you leave after rates fell, it earns less on the money it gets back, and you pay the
difference. If rates rose, you pay nothing.

### The market

Every quote is turned into payments, and all curves are solved together, so that every quote comes back exactly. The
derivatives that the solver needs are also the risk of every position.

```mermaid
flowchart LR
    quotes["Quotes<br/>swaps, basis, FRAs"] --> payments["Payments"]
    rules["Conventions<br/>and holidays"] --> payments
    payments --> solver["One solver<br/>for all curves"]
    solver --> curves["Curves"]
    solver --> derivatives["Derivatives"]
    curves --> value["Value and<br/>spreads"]
    derivatives --> risk["Risk and<br/>hedge"]
```

| Read more | |
| --- | --- |
| [The two rules](docs/mortgages.md) | The law, the formulas, which rule costs more, and what is an estimate |
| [Architecture](docs/architecture.md) | Modules, design decisions, how it is tested |
| [Data](data/README.md) | Where the rates come from, how they are derived, and the terms of the sources |
| [Contributing](CONTRIBUTING.md) | Commands, terms, rules |

## Limits

- The cost of leaving is an estimate. The law asks for averages of 20 trading days, and free sources only have rates of the
  end of a month. Your bank has the exact amount, and it may ask for less.
- The curves of the example use some [assumptions](data/README.md#the-example-market), because several quotes of the Swedish
  market are not public.
- No options yet, so no mortgage bonds that borrowers can pay back early. That is the next step, for the Danish market.
  [The full list](docs/architecture.md#limits).

## Cite

GitHub shows the citation under *Cite this repository*. It comes from [CITATION.cff](CITATION.cff).

## Disclaimer

For research and education. Not financial, legal or tax advice. A personal project, built only from public knowledge and
public data. It is not affiliated with or endorsed by EIOPA, Sveriges Riksbank, any bank or any employer.

## Licence

[MIT](LICENSE)
