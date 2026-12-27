import { useMemo, useState } from 'react'
import { Chart } from './Chart'
import { type Answer, type Question, report } from './engine'
import { NumberField } from './Fields'
import { day, days, isoDay, kronor, month, percent, signed } from './format'

/** The last market that made sense stays on the page while a number is wrong. */
export function Market({ start }: { start: Question }) {
  const [question, setQuestion] = useState(start)
  const [answer, setAnswer] = useState(() => report(start))
  const [mistake, setMistake] = useState('')
  const ask = (question: Question) => {
    setQuestion(question)
    try {
      setAnswer(report(question))
      setMistake('')
    } catch (error) {
      setMistake(error instanceof Error ? error.message : String(error))
    }
  }
  const { market, book } = question
  const setQuote = (name: string, value: number) => ask({ ...question, market: { ...market, quotes: { ...market.quotes, [name]: value } } })

  return (
    <>
      <section className="market">
        <div>
          <h2>The market of {day(market.date)}</h2>
          <p>Change a quote, and all curves are solved again together.</p>
          {mistake && (
            <p className="mistake" role="alert">
              {mistake}
            </p>
          )}
          <table className="quotes">
            <tbody>
              {answer.quotes.map(({ name }) => (
                <tr key={name}>
                  <th scope="row">{name}</th>
                  <td>
                    <NumberField label={name} value={market.quotes[name] ?? 0} digits={name.includes('/') ? 0 : 2} step={name.includes('/') ? 1 : 0.05} min={-100} max={100} unit={name.includes('/') ? ' bp' : '%'} onChange={(value) => setQuote(name, value)} />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <div>
          <h2>The rates that it expects</h2>
          <fieldset className="shape">
            <legend>Between the quotes, the overnight rate</legend>
            {(['smooth', 'steps'] as const).map((shape) => (
              <label key={shape}>
                <input type="radio" name="shape" checked={market.shape === shape} onChange={() => ask({ ...question, market: { ...market, shape } })} />
                {shape === 'smooth' ? 'moves smoothly' : 'stays constant'}
              </label>
            ))}
          </fieldset>
          <Forwards answer={answer} />
        </div>
      </section>
      <Book question={question} answer={answer} onAmount={(list, i, amount) => ask({ ...question, book: { ...book, [list]: book[list].map((it, at) => (at === i ? { ...it, amount } : it)) } })} />
    </>
  )
}

function Forwards({ answer }: { answer: Answer }) {
  const count = Math.min(...answer.curves.map((curve) => curve.points.length))
  const points = answer.curves[0]?.points.slice(0, count) ?? []
  const names: Record<string, string> = { 'SEK STIBOR-3M': 'STIBOR for 3 months', 'SEK SWESTR': 'SWESTR for one night' }
  const tones: Record<string, string> = { 'SEK STIBOR-3M': 'stibor', 'SEK SWESTR': 'swestr' }
  const ticks = points
    .map((point) => days(point.date))
    .filter((_, i) => i % 24 === 0)
    .map((at) => ({ at, text: isoDay(at).slice(0, 4) }))
  return (
    <Chart
      title="Rates that the market expects"
      x={points.map((point) => days(point.date))}
      showX={(x) => month(isoDay(x))}
      ticks={ticks}
      series={answer.curves.map((curve) => ({
        name: names[curve.name] ?? curve.name,
        values: curve.points.slice(0, count).map((point) => point.forward),
        tone: tones[curve.name] ?? 'swestr',
      }))}
      showY={(y) => percent(y)}
      at={0}
    />
  )
}

type List = 'trade' | 'bond' | 'floater'

function Book({ question, answer, onAmount }: { question: Question; answer: Answer; onAmount: (list: List, i: number, amount: number) => void }) {
  const { report } = answer
  // The engine answers in the order trades, bonds, floaters.
  const places = useMemo(() => (['trade', 'bond', 'floater'] as const).flatMap((list) => question.book[list].map((_, i) => [list, i] as const)), [question.book])
  const most = Math.max(...report.risk.map(Math.abs), 1)
  return (
    <section className="book">
      <h2>A book of bonds and swaps</h2>
      <p>What each position is worth in that market, and what the whole book gains or loses when one quote rises by 0.01%.</p>
      <div className="scroll">
        <table>
          <thead>
            <tr>
              <th scope="col">Position</th>
              <th scope="col">Amount, millions</th>
              <th scope="col">Price or rate</th>
              <th scope="col">Yield</th>
              <th scope="col">Duration</th>
              <th scope="col">Over swaps</th>
              <th scope="col">Value</th>
            </tr>
          </thead>
          <tbody>
            {report.positions.map((position, n) => {
              const [list, i] = places[n] ?? ['trade', 0]
              return (
                <tr key={`${position.name} ${n}`}>
                  <th scope="row">
                    {position.name}
                    {list === 'trade' && <small>{position.amount < 0 ? ' pays' : ' receives'} {percent(question.book.trade[i]?.rate ?? 0)}</small>}
                  </th>
                  <td>
                    <NumberField label={`Amount of ${position.name} in millions`} value={position.amount / 1e6} step={50} min={-1e6} max={1e6} onChange={(amount) => onAmount(list, i, amount * 1e6)} />
                  </td>
                  <td>{position.price ? position.price.clean.toFixed(3) : position.fair_rate !== null ? percent(position.fair_rate, 3) : ''}</td>
                  <td>{position.price && percent(position.price.yield)}</td>
                  <td>{position.price?.duration.toFixed(2)}</td>
                  <td>{position.spreads && `${position.spreads.asset_swap.toFixed(1).replace('-', '−')} bp`}</td>
                  <td>{kronor(position.value)}</td>
                </tr>
              )
            })}
          </tbody>
          <tfoot>
            <tr>
              <th scope="row" colSpan={6}>
                Together, in kronor
              </th>
              <td>{kronor(report.value)}</td>
            </tr>
          </tfoot>
        </table>
      </div>
      <div className="scroll">
        <table className="risk">
          <thead>
            <tr>
              <th scope="col">When this quote rises 0.01%</th>
              <th scope="col" colSpan={2}>
                The book gains, in kronor
              </th>
              <th scope="col">A trade that cancels it, millions</th>
            </tr>
          </thead>
          <tbody>
            {answer.quotes.map((quote, i) => {
              const [risk, hedge] = [report.risk[i] ?? 0, report.hedge[i] ?? 0]
              return (
                <tr key={quote.name}>
                  <th scope="row">{quote.name}</th>
                  <td className="bar">
                    <i className={risk < 0 ? 'loss' : 'gain'} style={{ width: `${(Math.abs(risk) / most) * 46}%` }} />
                  </td>
                  <td>{signed(risk)}</td>
                  <td>{Math.abs(hedge) < 5e4 ? '–' : `${hedge < 0 ? 'pay' : 'receive'} ${(Math.abs(hedge) / 1e6).toFixed(1)}`}</td>
                </tr>
              )
            })}
          </tbody>
        </table>
      </div>
    </section>
  )
}
