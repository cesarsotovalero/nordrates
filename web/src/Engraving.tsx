import { useMemo, useState } from 'react'
import type { Left, Month } from './engine'
import { days, month, percent } from './format'
import { useWidth } from './width'

const HEIGHT = 430
const [LEFT, RIGHT, ABOVE, BELOW] = [44, 12, 12, 28]

interface Props {
  months: Month[]
  left: Left
  /** Years of the whole fixed period, and those left of it. */
  whole: number
  rest: number
}

/** Every Swedish swap curve since the data starts, as the lines of a banknote. Two of them decide the cost. */
export function Engraving({ months, left, whole, rest }: Props) {
  const [box, width] = useWidth<HTMLDivElement>()
  const [pointed, setPointed] = useState<Month | null>(null)
  const { px, py, low, high, paths } = useMemo(() => {
    const rates = months.flatMap((month) => month.swaps.map((swap) => swap[1]))
    const [low, high] = [Math.floor(Math.min(...rates)), Math.ceil(Math.max(...rates))]
    const px = (years: number) => LEFT + ((years - 1) / 9) * (width - LEFT - RIGHT)
    const py = (rate: number) => HEIGHT - BELOW - ((rate - low) / (high - low)) * (HEIGHT - ABOVE - BELOW)
    const paths = new Map(months.map((month) => [month.date, smooth(month.swaps.map(([x, y]) => [px(x), py(y)]))]))
    return { px, py, low, high, paths }
  }, [months, width])

  const point = (event: React.PointerEvent) => {
    const at = event.currentTarget.getBoundingClientRect()
    const [x, y] = [event.clientX - at.left, event.clientY - at.top]
    const years = Math.min(10, Math.max(1, 1 + ((x - LEFT) / (width - LEFT - RIGHT)) * 9))
    const far = (month: Month) => Math.abs(py(between(month.swaps, years)) - y)
    setPointed(months.reduce((best, month) => (far(month) < far(best) ? month : best)))
  }
  const marks = Array.from({ length: high - low + 1 }, (_, i) => low + i)
  const { swap_then, swap_now } = left.rates
  const [then, now] = [Math.min(10, Math.max(1, whole)), Math.min(10, Math.max(1, rest))]
  const name = pointed && `${month(pointed.date)}, 5 years: ${percent(between(pointed.swaps, 5))}`

  return (
    <figure className="engraving">
      <figcaption className="legend">
        <span className="then">
          <i aria-hidden="true" />
          {month(left.then)}, {years(whole)} <b>{percent(swap_then)}</b>
        </span>
        <span className="now">
          <i aria-hidden="true" />
          {month(left.now)}, {years(rest)} <b>{percent(swap_now)}</b>
        </span>
      </figcaption>
      <div ref={box}>
        <svg
          width={width}
          height={HEIGHT}
          role="img"
          aria-label={`Swedish swap rates for 1 to 10 years, one line for the end of each month since ${month(months[0]?.date ?? '')}. For ${whole} years in ${month(left.then)}: ${percent(swap_then)}. For ${rest.toFixed(1)} years in ${month(left.now)}: ${percent(swap_now)}.`}
          onPointerMove={point}
          onPointerLeave={() => setPointed(null)}
        >
          {marks.map((mark) => (
            <g key={mark} className="grid">
              <line x1={LEFT} x2={width - RIGHT} y1={py(mark)} y2={py(mark)} />
              <text x={LEFT - 8} y={py(mark)} dy="0.35em" textAnchor="end">
                {percent(mark, 0)}
              </text>
            </g>
          ))}
          {(width > 480 ? [1, 2, 3, 5, 7, 10] : [1, 3, 5, 7, 10]).map((years) => (
            <text key={years} x={px(years)} y={HEIGHT - 6} textAnchor={years === 1 ? 'start' : years === 10 ? 'end' : 'middle'}>
              {years === 1 ? '1 year' : years === 10 ? '10 years' : years}
            </text>
          ))}
          <g className="all">
            {months.map((month) => (
              <path key={month.date} d={paths.get(month.date)} />
            ))}
          </g>
          {pointed && <path className="pointed" d={paths.get(pointed.date)} />}
          <path className="line then" d={paths.get(left.then)} />
          <path className="line now" d={paths.get(left.now)} />
          <circle className="then" cx={px(then)} cy={py(swap_then)} r="6" />
          <circle className="now" cx={px(now)} cy={py(swap_now)} r="6" />
        </svg>
      </div>
      <p className="note">
        {name ?? `Swedish swap rates, one line for each month since ${month(months[0]?.date ?? '')}.`}
      </p>
    </figure>
  )
}

export function between(rates: [number, number][], years: number): number {
  const after = rates.findIndex((rate) => rate[0] >= years)
  const [high, low] = [rates[after] ?? rates.at(-1), rates[after - 1]]
  if (!high) return 0
  return low ? low[1] + ((high[1] - low[1]) * (years - low[0])) / (high[0] - low[0]) : high[1]
}

export const years = (count: number) => {
  const text = count.toFixed(1).replace('.0', '')
  return `${text} ${text === '1' ? 'year' : 'years'}`
}

export const yearsBetween = (from: string, to: string) => (days(to) - days(from)) / 365.25

/** A curve through all points. Each point's direction is that between its neighbors. */
function smooth(points: [number, number][]): string {
  const at = (i: number) => points[Math.min(points.length - 1, Math.max(0, i))] ?? [0, 0]
  return points
    .map(([x, y], i) => {
      if (i === 0) return `M${x.toFixed(1)},${y.toFixed(1)}`
      const [a, b, c, d] = [at(i - 2), at(i - 1), at(i), at(i + 1)]
      const controls = [b[0] + (c[0] - a[0]) / 6, b[1] + (c[1] - a[1]) / 6, c[0] - (d[0] - b[0]) / 6, c[1] - (d[1] - b[1]) / 6]
      return `C${[...controls, x, y].map((value) => value.toFixed(1)).join(',')}`
    })
    .join('')
}
