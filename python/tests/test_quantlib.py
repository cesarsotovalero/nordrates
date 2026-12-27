"""Compares the engine with QuantLib, which other people wrote and many banks use."""

import datetime as dt
import random

import nordrates
import pytest
import QuantLib as ql

CALENDARS = {"Sweden": ql.Sweden(), "Norway": ql.Norway(), "Denmark": ql.Denmark(), "Euro": ql.TARGET()}
ACT360, ACT365, THIRTY = ql.Actual360(), ql.Actual365Fixed(), ql.Thirty360(ql.Thirty360.EurobondBasis)

# currency: calendar, overnight rate, its day count, payment delay, term rates with their months
MARKETS = {
    "SEK": (ql.Sweden(), "SWESTR", ACT360, 1, {"STIBOR-3M": 3}),
    "NOK": (ql.Norway(), "NOWA", ACT365, 2, {"NIBOR-3M": 3, "NIBOR-6M": 6}),
    "DKK": (ql.Denmark(), "DESTR", ACT360, 1, {"CIBOR-3M": 3, "CIBOR-6M": 6}),
    "EUR": (ql.TARGET(), "ESTR", ACT360, 1, {"EURIBOR-3M": 3, "EURIBOR-6M": 6}),
}
TODAYS = [dt.date(2026, 12, 23), dt.date(2026, 3, 27), dt.date(2025, 8, 29), dt.date(2024, 2, 29)]


def date(day):
    return ql.Date(day.day, day.month, day.year)


def handle(value):
    return ql.QuoteHandle(ql.SimpleQuote(value))


def text(day):
    return day.to_date().isoformat()


def currency(name):
    return {"SEK": ql.SEKCurrency, "NOK": ql.NOKCurrency, "DKK": ql.DKKCurrency, "EUR": ql.EURCurrency}[name]()


def overnight(name, curve=None):
    calendar, rate, count, _, _ = MARKETS[name]
    return ql.OvernightIndex(rate, 0, currency(name), calendar, count, curve or ql.YieldTermStructureHandle())


def term(name, rate, curve=None):
    calendar, _, _, _, rates = MARKETS[name]
    period = ql.Period(rates[rate], ql.Months)
    args = (rate, period, 2, currency(name), calendar, ql.ModifiedFollowing, False, ACT360)
    return ql.IborIndex(*args, curve or ql.YieldTermStructureHandle())


@pytest.mark.parametrize("name", CALENDARS)
def test_business_days(name):
    # The euro payment system had other holidays in its first years.
    day = dt.date(2002 if name == "Euro" else 1995, 1, 1)
    while day < dt.date(2070, 1, 1):
        assert nordrates.is_business_day(name, day) == CALENDARS[name].isBusinessDay(date(day)), day
        day += dt.timedelta(1)


@pytest.mark.parametrize("name", MARKETS)
def test_payments_of_swaps(name):
    """Every payment day, period and part of a year of 400 swaps in each currency."""
    calendar, rate, count, delay, terms = MARKETS[name]
    chance = random.Random(name)
    for _ in range(400):
        start = calendar.adjust(ql.Date(chance.randint(43000, 55000)))
        years = chance.randint(1, 30)
        end = start + ql.Period(years, ql.Years)

        def periods(months):
            rule = ql.DateGeneration.Backward
            follow = ql.ModifiedFollowing
            days = list(ql.Schedule(start, end, ql.Period(months, ql.Months), calendar, follow, follow, rule, False))
            return list(zip(days, days[1:]))

        expected = []
        for a, b in periods(12):
            paid = calendar.advance(b, delay, ql.Days)
            expected.append((text(paid), pytest.approx(count.yearFraction(a, b), abs=1e-14), (text(a), text(b))))
        assert nordrates.payments(f"{name} {rate} {years}Y", start.to_date()) == expected

        for ibor, months in terms.items():
            fixed = [(text(b), pytest.approx(THIRTY.yearFraction(a, b), abs=1e-14), None) for a, b in periods(12)]
            floating = [(text(b), 0.0, (text(a), text(b))) for a, b in periods(months)]
            assert nordrates.payments(f"{name} {ibor} {years}Y", start.to_date()) == fixed + floating


def generate(chance, name, shape, today):
    """Quotes that look like a market: a smooth curve with some noise, and a term rate above the overnight rate."""
    _, rate, _, _, terms = MARKETS[name]
    level, slope = chance.uniform(-0.5, 5), chance.uniform(-1, 1.5)
    ibor = chance.choice(list(terms))
    spread = chance.uniform(0.05, 0.4)

    def at(years):
        return round(level + slope * (1 - 0.8 ** years) + chance.uniform(-0.03, 0.03), 4)

    quotes = {f"{name} {rate}": at(0)}
    for tenor, years in [("1M", 1 / 12), ("3M", 0.25), ("6M", 0.5), ("1Y", 1), ("2Y", 2), ("3Y", 3), ("5Y", 5), ("7Y", 7), ("10Y", 10), ("20Y", 20), ("30Y", 30)]:
        quotes[f"{name} {rate} {tenor}"] = at(years)
    quotes[f"{name} {ibor}"] = at(0.25) + spread
    for years in (1, 2, 3, 5, 7, 10, 15, 20, 30):
        quotes[f"{name} {ibor} {years}Y"] = at(years) + spread
    return {"date": today, "shape": shape, "quotes": quotes}, ibor


class Reference:
    """The same curves in QuantLib, one after the other."""

    def __init__(self, market, name, ibor):
        calendar, rate, count, delay, terms = MARKETS[name]
        self.today = date(market["date"])
        ql.Settings.instance().evaluationDate = self.today
        kind = ql.PiecewiseNaturalLogCubicDiscount if market["shape"] == "smooth" else ql.PiecewiseLogLinearDiscount
        accuracy = ql.IterativeBootstrap(1e-14)
        quotes = {quote[4:].strip(): value / 100 for quote, value in market["quotes"].items()}
        helpers = []
        index = overnight(name)
        for quote, value in quotes.items():
            if quote == rate:
                helpers.append(ql.DepositRateHelper(handle(value), index))
            elif quote.startswith(rate + " "):
                period = ql.Period(quote.split()[1])
                helpers.append(
                    ql.OISRateHelper(
                        2, period, handle(value), index, ql.YieldTermStructureHandle(), False, delay,
                        ql.Following, ql.Annual, calendar, ql.Period(0, ql.Days), 0.0, ql.Pillar.LastRelevantDate,
                    )
                )
        self.discount = kind(self.today, helpers, ACT365, accuracy)
        self.discount.enableExtrapolation()
        discount = ql.YieldTermStructureHandle(self.discount)
        index = term(name, ibor)
        helpers = []
        for quote, value in quotes.items():
            if quote == ibor:
                helpers.append(ql.DepositRateHelper(handle(value), index))
            elif quote.startswith(ibor + " "):
                helpers.append(
                    ql.SwapRateHelper(
                        handle(value), ql.Period(quote.split()[1]), calendar, ql.Annual, ql.ModifiedFollowing,
                        THIRTY, index, ql.QuoteHandle(), ql.Period(0, ql.Days), discount,
                    )
                )
        self.growth = kind(self.today, helpers, ACT365, accuracy)
        self.growth.enableExtrapolation()
        self.name, self.ibor = name, ibor
        self.engine = ql.DiscountingSwapEngine(discount)

    def swap(self, start, years, rate, amount):
        calendar, _, _, _, terms = MARKETS[self.name]
        end = start + ql.Period(years, ql.Years)
        follow, rule = ql.ModifiedFollowing, ql.DateGeneration.Backward
        fixed, floating = (
            ql.Schedule(start, end, ql.Period(months, ql.Months), calendar, follow, follow, rule, False)
            for months in (12, terms[self.ibor])
        )
        index = term(self.name, self.ibor, ql.YieldTermStructureHandle(self.growth))
        swap = ql.VanillaSwap(ql.VanillaSwap.Receiver, amount, fixed, rate / 100, THIRTY, floating, index, 0.0, ACT360)
        swap.setPricingEngine(self.engine)
        return swap


CASES = [(name, shape, seed) for name in MARKETS for shape in ("steps", "smooth") for seed in range(12)]


@pytest.mark.parametrize("name,shape,seed", CASES)
def test_curves_and_swaps(name, shape, seed):
    chance = random.Random(f"{name}{shape}{seed}")
    today = chance.choice(TODAYS)
    market, ibor = generate(chance, name, shape, today)
    ours, theirs = nordrates.Market(market), Reference(market, name, ibor)
    rate = MARKETS[name][1]
    for days in range(1, 30 * 365, 13):
        day = today + dt.timedelta(days)
        assert ours.discount(f"{name} {rate}", day) == pytest.approx(theirs.discount.discount(date(day)), abs=1e-10)
        assert ours.discount(f"{name} {ibor}", day) == pytest.approx(theirs.growth.discount(date(day)), abs=1e-10)
    for _ in range(5):
        start = MARKETS[name][0].adjust(date(today) + chance.randint(3, 1500))
        years, fixed, amount = chance.randint(1, 20), chance.uniform(0, 6), chance.uniform(-1e8, 1e8)
        swap = theirs.swap(start, years, fixed, amount)
        trade = {"instrument": f"{name} {ibor} {years}Y", "rate": fixed, "amount": amount, "start": start.to_date()}
        value = ours.value(trade)
        assert value["value"] == pytest.approx(swap.NPV(), abs=1e-2)  # one cent or öre, for up to 100 million
        assert value["fair_rate"] == pytest.approx(swap.fairRate() * 100, abs=1e-8)


@pytest.mark.parametrize("name,shape", [(name, shape) for name in MARKETS for shape in ("steps", "smooth")])
def test_risk_is_what_happens_when_quotes_move(name, shape):
    """The derivatives of our engine against new curves in QuantLib, with each quote moved up and down."""
    chance = random.Random(name + shape)
    today = TODAYS[0]
    market, ibor = generate(chance, name, shape, today)
    start = Reference(market, name, ibor).discount.referenceDate() + 400
    start = MARKETS[name][0].adjust(start)
    engine = nordrates.Market(market)
    trade = {"instrument": f"{name} {ibor} 12Y", "rate": 2.0, "amount": 1e8, "start": start.to_date()}
    risk = dict(zip(engine.quotes, engine.value(trade)["risk"]))
    assert len(risk) == len(market["quotes"])
    for quote in market["quotes"]:
        values = []
        for move in (0.01, -0.01):
            quotes = market["quotes"] | {quote: market["quotes"][quote] + move}
            values.append(Reference(market | {"quotes": quotes}, name, ibor).swap(start, 12, 2.0, 1e8).NPV())
        assert risk[quote] == pytest.approx((values[0] - values[1]) / 2, abs=0.5), quote  # of up to 100,000


def test_forward_rate_agreements():
    market = {
        "date": TODAYS[0],
        "shape": "steps",
        "quotes": {"SEK STIBOR-3M": 2.1, "SEK STIBOR-3M MAR27": 2.2, "SEK STIBOR-3M JUN27": 2.35, "SEK STIBOR-3M DEC27": 2.6},
    }
    ql.Settings.instance().evaluationDate = date(market["date"])
    helpers = [ql.DepositRateHelper(handle(0.021), term("SEK", "STIBOR-3M"))]
    for (month, year), value in zip([(3, 2027), (6, 2027), (12, 2027)], (2.2, 2.35, 2.6)):
        first = ql.IMM.nextDate(ql.Date(1, month, year))
        helpers.append(ql.FuturesRateHelper(handle(100 - value), first, ql.IMM.nextDate(first), ACT360))
    curve = ql.PiecewiseLogLinearDiscount(date(market["date"]), helpers, ACT365, ql.IterativeBootstrap(1e-14))
    ours = nordrates.Market(market)
    for days in range(1, 440):
        day = market["date"] + dt.timedelta(days)
        assert ours.discount("SEK STIBOR-3M", day) == pytest.approx(curve.discount(date(day)), abs=1e-10), day


@pytest.mark.parametrize("name", ["SEK", "NOK", "DKK"])
def test_currency_basis(name):
    """Kronor against euros, at the overnight rates of both, with a spread on the kronor."""
    chance = random.Random(name)
    today = TODAYS[0]
    ours, ibor = generate(chance, name, "smooth", today)
    euros, euribor = generate(chance, "EUR", "smooth", today)
    spreads = {years: round(chance.uniform(-30, 10), 1) for years in (1, 2, 3, 5, 7, 10)}
    quotes = ours["quotes"] | euros["quotes"] | {f"{name}/EUR {years}Y": spread for years, spread in spreads.items()}
    market = nordrates.Market(ours | {"quotes": quotes})
    kronor, euro = Reference(ours, name, ibor), Reference(euros, "EUR", euribor)
    calendar = ql.JointCalendar(MARKETS[name][0], ql.TARGET())
    curves = [ql.YieldTermStructureHandle(reference.discount) for reference in (euro, kronor)]
    helpers = [
        ql.ConstNotionalCrossCurrencyBasisSwapRateHelper(
            handle(spread / 1e4), ql.Period(years, ql.Years), 2, calendar, ql.ModifiedFollowing, False,
            overnight("EUR", curves[0]), overnight(name, curves[1]), curves[0], True, False, ql.Quarterly, 0,
        )
        for years, spread in spreads.items()
    ]
    curve = ql.PiecewiseNaturalLogCubicDiscount(date(today), helpers, ACT365, ql.IterativeBootstrap(1e-14))
    for days in range(1, 3650, 7):
        day = today + dt.timedelta(days)
        assert market.discount(f"{name}/EUR", day) == pytest.approx(curve.discount(date(day)), abs=1e-9), day


def bond(coupon, maturity, paid=ql.Following):
    issued = maturity - ql.Period(40, ql.Years)
    schedule = ql.Schedule(
        issued, maturity, ql.Period(1, ql.Years), ql.NullCalendar(), ql.Unadjusted, ql.Unadjusted,
        ql.DateGeneration.Backward, False,
    )
    return ql.FixedRateBond(2, 100, schedule, [coupon / 100], THIRTY, paid, 100, issued, ql.Sweden())


def test_bonds():
    chance = random.Random(1)
    for _ in range(500):
        settlement = ql.Sweden().adjust(ql.Date(chance.randint(43000, 50000)))
        maturity = settlement + chance.randint(20, 11000)
        maturity = ql.Date(min(maturity.dayOfMonth(), 28), maturity.month(), maturity.year())
        if maturity <= settlement:
            continue
        coupon, percent = round(chance.uniform(0, 6), 2), round(chance.uniform(-1, 8), 3)
        ours = {"coupon": coupon, "maturity": maturity.to_date()}
        theirs = bond(coupon, maturity, ql.Unadjusted)  # yields count from the days in the contract
        rate = ql.InterestRate(percent / 100, THIRTY, ql.Compounded, ql.Annual)
        price = nordrates.bond_price(ours, settlement.to_date(), **{"yield": percent})
        functions = ql.BondFunctions
        assert price["clean"] == pytest.approx(functions.cleanPrice(theirs, rate, settlement), abs=1e-9)
        assert price["accrued"] == pytest.approx(functions.accruedAmount(theirs, settlement), abs=1e-10)
        assert price["duration"] == pytest.approx(functions.duration(theirs, rate, ql.Duration.Modified, settlement), abs=1e-9)
        assert price["convexity"] == pytest.approx(functions.convexity(theirs, rate, settlement), abs=1e-8)
        again = nordrates.bond_price(ours, settlement.to_date(), clean=price["clean"])
        assert again["yield"] == pytest.approx(percent, abs=1e-9)


@pytest.mark.parametrize("seed", range(20))
def test_spreads_of_bonds(seed):
    chance = random.Random(seed)
    market, _ = generate(chance, "SEK", "smooth", chance.choice(TODAYS))
    reference = Reference(market, "SEK", "STIBOR-3M")
    settlement = ql.Sweden().advance(reference.today, 2, ql.Days)
    maturity = settlement + chance.randint(500, 5000)
    maturity = ql.Date(min(maturity.dayOfMonth(), 28), maturity.month(), maturity.year())
    coupon, clean = round(chance.uniform(0, 5), 2), round(chance.uniform(70, 120), 3)
    ours = {"coupon": coupon, "maturity": maturity.to_date()}
    spreads = nordrates.Market(market).spreads(ours, settlement.to_date(), clean)
    theirs = bond(coupon, maturity)
    price = ql.BondPrice(clean, ql.BondPrice.Clean)

    spread = ql.BondFunctions.zSpread(
        theirs, price, reference.discount, ACT365, ql.Continuous, ql.Annual, settlement, 1e-13, 1000, 0.0
    )
    assert spreads["curve"] == pytest.approx(spread * 1e4, abs=1e-5)

    index = term("SEK", "STIBOR-3M", ql.YieldTermStructureHandle(reference.growth))
    follow, rule = ql.ModifiedFollowing, ql.DateGeneration.Backward
    quarters = ql.Schedule(settlement, maturity, ql.Period(3, ql.Months), ql.Sweden(), follow, follow, rule, False)
    swap = ql.AssetSwap(True, theirs, clean, index, 0.0, quarters, ACT360, True)
    swap.setPricingEngine(reference.engine)
    assert spreads["asset_swap"] == pytest.approx(swap.fairSpread() * 1e4, abs=1e-4)


@pytest.mark.parametrize("name", MARKETS)
def test_averages_of_overnight_rates(name):
    calendar, rate, count, _, _ = MARKETS[name]
    chance = random.Random(name)
    first = ql.Date(2, 1, 2023)
    fixings, day = {}, calendar.adjust(first)
    index = overnight(name)
    ql.Settings.instance().evaluationDate = ql.Date(1, 6, 2025)
    while day < ql.Date(1, 6, 2025):
        fixings[day] = round(chance.uniform(-0.5, 5), 3)
        index.addFixing(day, fixings[day] / 100, True)
        day = calendar.advance(day, 1, ql.Days)
    ours = {text(day): rate for day, rate in fixings.items()}
    for _ in range(50):
        start = calendar.adjust(first + chance.randint(0, 400))
        end = calendar.adjust(start + chance.randint(1, 400))
        coupon = ql.OvernightIndexedCoupon(end, 1.0, start, end, index)
        average = nordrates.average(name, ours, start.to_date(), end.to_date())
        assert average == pytest.approx(coupon.rate() * 100, abs=1e-11)


def test_swaps_that_have_started():
    chance = random.Random(5)
    market, ibor = generate(chance, "SEK", "smooth", TODAYS[0])
    reference = Reference(market, "SEK", ibor)
    calendar, today = ql.Sweden(), reference.today
    curve = ql.YieldTermStructureHandle(reference.growth)
    index, nights = term("SEK", ibor, curve), overnight("SEK", ql.YieldTermStructureHandle(reference.discount))
    fixings = {"SEK STIBOR-3M": {}, "SEK SWESTR": {}}
    day = calendar.adjust(today - 800)
    while day < today:
        for name, published in (("SEK STIBOR-3M", index), ("SEK SWESTR", nights)):
            fixings[name][text(day)] = round(chance.uniform(1, 4), 3)
            published.addFixing(day, fixings[name][text(day)] / 100, True)
        day = calendar.advance(day, 1, ql.Days)
    engine = nordrates.Market(market | {"fixings": fixings})
    for _ in range(30):
        start = calendar.adjust(today - chance.randint(5, 700))
        years = chance.randint(3, 9)
        trade = {"rate": 2.5, "amount": 1e8, "start": start.to_date()}
        value = engine.value(trade | {"instrument": f"SEK {ibor} {years}Y"})["value"]
        assert value == pytest.approx(reference.swap(start, years, 2.5, 1e8).NPV(), abs=1e-2)
        follow, rule = ql.ModifiedFollowing, ql.DateGeneration.Backward
        schedule = ql.Schedule(
            start, start + ql.Period(years, ql.Years), ql.Period(1, ql.Years), calendar, follow, follow, rule, False
        )
        swap = ql.OvernightIndexedSwap(ql.OvernightIndexedSwap.Receiver, 1e8, schedule, 0.025, ACT360, nights, 0.0, 1)
        swap.setPricingEngine(reference.engine)
        value = engine.value(trade | {"instrument": f"SEK SWESTR {years}Y"})["value"]
        assert value == pytest.approx(swap.NPV(), abs=1e-2)
    index.clearFixings()
    nights.clearFixings()
