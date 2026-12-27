import { useMemo, useState } from 'react'
import { Chart } from './Chart'
import { Engraving, years, yearsBetween } from './Engraving'
import { type Leaving, type Left, type Month, leave } from './engine'
import { DateField, NumberField } from './Fields'
import { about, day, days, isoDay, kronor, later, month, percent } from './format'

/** The rule changed for rates that are fixed from this day on. */
const NEW_RULE = '2025-07-01'

export function Leave({ months }: { months: Month[] }) {
  const [first, last] = [months[0]?.date ?? '', months.at(-1)?.date ?? '']
  // Five years at the average rate of Swedbank in October 2023.
  const [loan, setLoan] = useState({ amount: 3_000_000, rate: 3.91, amortisation: 0, fixed_from: '2023-10-31', repaid: last, change: 0 })
  const [term, setTerm] = useState(5)
  const change = (part: Partial<typeof loan>) => setLoan({ ...loan, ...part })
  const fixed_until = later(loan.fixed_from, term)
  const lastDay = isoDay(days(fixed_until) - 1)
  const repaid = loan.repaid < loan.fixed_from ? loan.fixed_from : loan.repaid > lastDay ? lastDay : loan.repaid

  const answer = useMemo(() => {
    const question: Leaving = { ...loan, fixed_until, repaid }
    try {
      return leave(question)
    } catch (error) {
      return error instanceof Error ? error.message : String(error)
    }
  }, [loan, fixed_until, repaid])

  return (
    <section className="leave">
      <div className="ask">
        <h1>What does it cost to leave a Swedish mortgage early?</h1>
        <p className="sentence">
          I have a loan of <NumberField label="Loan in kronor" value={loan.amount} min={10_000} max={1e9} step={100_000} onChange={(amount) => change({ amount })} /> kronor at{' '}
          <NumberField label="Rate in percent" value={loan.rate} min={0} max={20} step={0.05} digits={2} unit="%" onChange={(rate) => change({ rate })} />, fixed on{' '}
          <DateField label="Day on which the rate was fixed" value={loan.fixed_from} min={first} max={last} onChange={(fixed_from) => change({ fixed_from })} /> for{' '}
          <NumberField label="Years of the fixed rate" value={term} min={1} max={10} onChange={(years) => setTerm(Math.round(years))} /> {term === 1 ? 'year' : 'years'}. I pay off{' '}
          <NumberField label="Kronor paid off in a year" value={loan.amortisation} min={0} max={loan.amount} step={10_000} onChange={(amortisation) => change({ amortisation })} /> kronor a year, and leave on{' '}
          <DateField label="Day on which the loan is paid back" value={repaid} min={loan.fixed_from} max={lastDay} onChange={(repaid) => change({ repaid })} />.
        </p>
        {typeof answer === 'string' ? (
          <p className="mistake" role="alert">
            {answer}
          </p>
        ) : (
          <Answer left={answer.left} loan={{ ...loan, fixed_until, repaid }} />
        )}
      </div>
      {typeof answer !== 'string' && (
        <>
          <Engraving months={months} left={answer.left} whole={term} rest={yearsBetween(repaid, fixed_until)} />
          <div className="months">
            <h2>The cost of leaving in another month</h2>
            <p>
              {last < lastDay ? (
                <>
                  The rates are known until {month(last)}. After that, the dashed lines assume that they change by{' '}
                  <NumberField label="Change of the rates in points" value={loan.change} min={-5} max={5} step={0.25} onChange={(by) => change({ change: by })} /> points and stay there.
                </>
              ) : (
                'All rates are known.'
              )}{' '}
              Click on a month to leave then.
            </p>
            <Chart
              title="Cost of leaving, by month"
              x={answer.months.map((left) => days(left.repaid))}
              showX={(x) => month(isoDay(x))}
              ticks={januaries(answer.months)}
              series={[
                { name: 'Old rule', values: answer.months.map((left) => left.old), tone: 'old' },
                { name: 'New rule', values: answer.months.map((left) => left.new), tone: 'new' },
              ]}
              showY={kronor}
              zero
              at={answer.months.findIndex((left) => left.repaid >= repaid)}
              known={answer.months.findLastIndex((left) => left.repaid <= last)}
              onPick={(i) => change({ repaid: answer.months[i]?.repaid ?? repaid })}
            />
          </div>
        </>
      )}
    </section>
  )
}

function Answer({ left, loan }: { left: Left; loan: Leaving }) {
  const isNew = loan.fixed_from >= NEW_RULE
  const other = isNew ? left.old : left.new
  const { swap_then, swap_now, covered_now } = left.rates
  const [whole, rest] = [years(yearsBetween(loan.fixed_from, loan.fixed_until)), years(yearsBetween(loan.repaid, loan.fixed_until))]
  return (
    <>
      <p className="answer" aria-live="polite">
        {left.allowed < 50 ? (
          <>
            The bank may ask for <strong>nothing.</strong>
          </>
        ) : (
          <>
            The bank may ask for about <strong>{about(left.allowed)} kronor.</strong>
          </>
        )}
      </p>
      <p>
        The rate was fixed {isNew ? 'after' : 'before'} the law changed on {day(NEW_RULE)}, so the {isNew ? 'new' : 'old'} rule applies. Under the{' '}
        {isNew ? 'old' : 'new'} rule it would be {other < 50 ? 'nothing' : `about ${about(other)} kronor`}.
      </p>
      <dl className="rules">
        <div className={isNew ? 'old' : 'old applies'}>
          <dt>Old rule</dt>
          <dd>
            Your own rate of {percent(loan.rate)}, less that of covered bonds for {rest}, {percent(covered_now)}, plus one point.
          </dd>
        </div>
        <div className={isNew ? 'new applies' : 'new'}>
          <dt>New rule</dt>
          <dd>
            The swap rate for {whole} when you fixed, {percent(swap_then)}, less that for the {rest} left, {percent(swap_now)}. Your own rate doesn’t matter.
          </dd>
        </div>
      </dl>
    </>
  )
}

function januaries(months: Left[]) {
  const all = months.filter((left) => left.repaid.slice(5, 7) === '12').map((left) => ({ at: days(left.repaid) + 1, text: String(Number(left.repaid.slice(0, 4)) + 1) }))
  return all
}
