# Data

Everything here comes from public sources. No data vendor, no bank and no employer.

| File | What it has |
| --- | --- |
| `sweden.csv` | Swedish swap rates for 1 to 10 years, and yields of covered bonds for 2 and 5 years, at the end of each month |
| `conventions.toml` | How swaps in kronor, kroner and euro count days and pay. Every line is compared with QuantLib in a test |
| `update.py` | Writes `sweden.csv` again, from the files of EIOPA and the interface of the Riksbank |
| [`../examples/sweden.toml`](../examples/sweden.toml) | The market of the example, 30 November 2026 |

## Swap rates

Nobody publishes Swedish swap rates for free. But EIOPA, the insurance authority of the European Union, publishes the
[curve](https://www.eiopa.europa.eu/tools-and-data/risk-free-interest-rate-term-structures_en) that insurers must use, once
a month since December 2015. For kronor it is made from swaps of a yearly fixed rate against three-month STIBOR, less a few
hundredths of a percent for the credit risk of banks. Both steps can be undone:

$$\text{swap rate}_n = \frac{1 - P_n}{P_1 + \dots + P_n} + \text{adjustment}, \qquad P_n = (1 + \text{rate}_n)^{-n}$$

- EIOPA rounds its rates to 0.001% and the adjustment to 0.01%, so a swap rate can be off by about 0.005%.
- EIOPA uses only the terms with enough trading: 1 to 10 years until 2019, and since then fewer each time, down to 2, 3, 5
  and 10 years. The terms in between, and one year, lie on EIOPA's own curve.

## Covered bonds

The Riksbank publishes the yields of Swedish mortgage bonds for 2 and 5 years every day, as series `SEMB2YCACOMB` and
`SEMB5YCACOMB`. The file has the last one of each month.

## The example market

| Quotes | Source |
| --- | --- |
| Swaps against STIBOR | The last row of `sweden.csv`, for the terms that EIOPA uses |
| STIBOR against SWESTR | An assumption: 0.22% for all terms. EIOPA's adjustment is half of the average difference between STIBOR and swaps on SWESTR over a year, and that was 0.11% |
| SWESTR for 3 months | The yield of Treasury bills of that day, from the Riksbank, for lack of a public quote |
| Bonds | Their terms come from the [National Debt Office](https://www.riksgalden.se) and from [SCBC](https://www.sbab.se). Their yields lie on a line between those that the Riksbank publishes for 2, 5 and 10 years, so they are not the prices of these very bonds |

## Terms of the sources

- **EIOPA**: © EIOPA, reproduction is authorised if the source is named. Source: EIOPA, European Insurance and Occupational
  Pensions Authority, <https://eiopa.europa.eu/>. This document has been drafted using material downloaded from the EIOPA
  website. EIOPA does not endorse this publication and in no way is liable for copyright or other intellectual property
  rights infringements nor for any damages caused to third-parties through this publication.
- **Sveriges Riksbank**: source of the yields and of [SWESTR](https://www.riksbank.se/en-gb/statistics/swestr/), of which it
  is the administrator. `tests/swestr.csv` has the rates, averages and index values that it published. What nordrates
  calculates from them is not published or approved by the Riksbank.
