# Leaving a Swedish mortgage early

Whoever pays back a Swedish mortgage before its fixed rate ends may have to compensate the bank: *ränteskillnadsersättning*.
The law decides how much a bank may ask at most. It changed on 1 July 2025.

| | Old rule | New rule |
| --- | --- | --- |
| For rates fixed | 1 July 2014 to 30 June 2025 | since 1 July 2025 |
| What the bank loses | the rate of the customer | the swap rate of the day on which the rate was fixed |
| What it earns instead | the rate of covered bonds plus one point | the swap rate of today for the time that is left |

The day on which the **rate was fixed** decides, not the day on which the loan is paid back.

## The calculation

$B_t$ is the loan before payment $t$, $a_t$ what is paid off, and $\tau_t$ the years from the repayment to that payment.
Months have 30 days. Rates for a month are $(1 + r)^{1/12} - 1$.

**Old rule**: all payments of the customer, at the rate $c$ of covered bonds for the time that is left plus one point, less
the loan.

$$\sum_t \frac{B_t \cdot r_{\text{customer}} / 12 + a_t}{(1 + c + 1\%)^{\tau_t}} - B$$

**New rule**: the difference between two swap rates on what is left of the loan, at today's value. $s_0$ is the swap rate for
the whole fixed period when the rate was fixed, and $s_1$ that for the time that is left when the loan is paid back.

$$\sum_t \frac{B_t \cdot \left[(1 + s_0)^{1/12} - (1 + s_1)^{1/12}\right]}{(1 + s_1)^{\tau_t}}$$

Neither can be less than zero: a customer who leaves after rates rose gets nothing. Swap rates between two terms lie on a
straight line, and past the longest term the longest one is used.

The code is in [`src/mortgage.rs`](../src/mortgage.rs), about 60 lines.

## Which rule costs more

Take a loan at the swap rate plus a margin $m$, and covered bonds at the swap rate plus $b$. For each krona and year that
is left, the old rule asks for about $s_0 + m - (s_1 + b + 1\%)$ and the new rule for $s_0 - s_1$. So

> the new rule is cheaper for the customer only if the margin is more than one point plus $b$.

$1\% + b$ was between 1.2 and 1.5 points at the end of each month from October 2023 to November 2026. The margin of the
average five-year loan of Swedbank, by its [published averages](https://www.swedbank.se/privat/boende-och-bolan/bolanerantor/historiska-genomsnittsrantor.html), was between 0.5
and 1.4 points, and above that limit in one month of 38, July 2024:

| Fixed for five years in | Swedbank's average | Swap rate | Margin | Limit |
| --- | ---: | ---: | ---: | ---: |
| October 2023 | 3.91% | 3.40% | 0.51 | 1.55 |
| July 2024 | 3.70% | 2.30% | 1.40 | 1.35 |
| July 2025 | 3.16% | 2.40% | 0.76 | 1.30 |
| November 2026 | 3.74% | 2.91% | 0.83 | 1.35 |

So for most of these customers the new rule asks for more once rates fall. That is for five years at the average rate. Other
banks, terms and customers have other margins, and both columns of rates are for the end of the month while the bank's average
is for all of it.

## What is an estimate here

- **The law asks for averages of 20 trading days**, before the rate was fixed and before the loan is paid back. No free
  source has daily swap rates, so nordrates uses the last day of the month that ended before each day. If you know the
  averages, `compensation` in Python takes them.
- For covered bonds there are two terms, 2 and 5 years. Below and above them the nearest one is used.
- For less than a year the rate for one year is used. The authority points to STIBOR for three months there.
- Payments are every month. With payments every quarter the result is a little lower.
- Banks may ask for less than the law allows, and some do when you stay a customer.

## Compared with published examples

Finansinspektionen calculated the old rule for a loan of 1,000,000 kronor with 24 months left, 20,000 kronor paid off each
year and a rate to compare with of 3.548% ([memo of 17 June 2025](https://fi.se/contentassets/2d0e3ea14e69484ca2c8032dba8885f7/beslutspromemoria-forslag-till-nya-allmanna-rad-om-krediter-i-konsumentforhallanden.pdf), table 1). It doesn't
say how often interest is paid. With one payment a year, nordrates is always within 1%:

| Rate of the customer | Finansinspektionen | nordrates |
| ---: | ---: | ---: |
| 5.50% | 36,420 | 36,692 |
| 5.25% | 31,761 | 31,993 |
| 5.00% | 27,102 | 27,294 |
| 4.75% | 22,443 | 22,594 |
| 4.50% | 17,784 | 17,895 |

No authority has published an example of the new rule with all its numbers.

## Sources

- The law: konsumentkreditlagen (2026:1011), chapter 8, sections 29 and 30. The rule came with
  [proposition 2024/25:97](https://www.regeringen.se/rattsliga-dokument/proposition/2025/02/prop.-20242597), in force since 1 July 2025.
- The method: general advice of Finansinspektionen, [FFFS 2026:32](https://www.fi.se/contentassets/74c51daffe0b4704b91de890a08d8f89/fs2632.pdf), and
  the [memo](https://fi.se/contentassets/2d0e3ea14e69484ca2c8032dba8885f7/beslutspromemoria-forslag-till-nya-allmanna-rad-om-krediter-i-konsumentforhallanden.pdf) behind it.
- For customers, in Swedish: [the consumers' banking and finance bureau](https://konsumenternasbankochfinansbyra.se/lan--betalningar/lan/bolan/ranteskillnadsersattning).
