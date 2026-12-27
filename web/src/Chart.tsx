import { useId, useState } from 'react'
import { step as roundStep } from './format'
import { useWidth } from './width'

export interface Series {
  name: string
  values: number[]
  /** A class that sets the color. */
  tone: string
}

interface Props {
  title: string
  x: number[]
  showX: (x: number) => string
  /** Marks on the horizontal axis. */
  ticks: { at: number; text: string }[]
  series: Series[]
  showY: (y: number) => string
  /** The position that is shown when nobody points at the chart. By default the last one. */
  at?: number
  /** After this position the values are assumptions, and the lines are dashed. */
  known?: number
  /** The vertical axis starts at zero. */
  zero?: boolean
  onPick?: (position: number) => void
}

const HEIGHT = 300

/** Lines over one horizontal axis. The legend shows the values at the position under the pointer. */
export function Chart({ title, x, showX, ticks, series, showY, at, known = x.length - 1, zero, onPick }: Props) {
  const [box, width] = useWidth<HTMLDivElement>()
  const [pointed, setPointed] = useState<number | null>(null)
  const id = useId()

  const all = series.flatMap((s) => s.values)
  const [low, high] = [Math.min(...all, ...(zero ? [0] : [])), Math.max(...all)]
  const unit = roundStep(high - low || 1)
  const bottom = Math.floor(low / unit) * unit
  const top = Math.ceil(high / unit) * unit > bottom ? Math.ceil(high / unit) * unit : bottom + unit
  const marks = Array.from({ length: Math.round((top - bottom) / unit) + 1 }, (_, i) => bottom + i * unit)
  const [left, right, above, below] = [62, 16, 10, 26]
  const [first, last] = [x[0] ?? 0, x.at(-1) ?? 1]
  const px = (value: number) => left + ((value - first) / (last - first || 1)) * (width - left - right)
  const py = (value: number) => HEIGHT - below - ((value - bottom) / (top - bottom)) * (HEIGHT - above - below)
  const line = (values: number[], from: number, to: number) =>
    values
      .slice(from, to + 1)
      .map((value, i) => `${i ? 'L' : 'M'}${px(x[from + i] ?? 0).toFixed(1)},${py(value).toFixed(1)}`)
      .join('')

  const shown = Math.min(x.length - 1, pointed ?? at ?? x.length - 1)
  const nearest = (clientX: number) => {
    const from = box.current?.getBoundingClientRect().left ?? 0
    const value = first + ((clientX - from - left) / (width - left - right)) * (last - first)
    return x.reduce((best, _, i) => (Math.abs((x[i] ?? 0) - value) < Math.abs((x[best] ?? 0) - value) ? i : best), 0)
  }

  return (
    <figure className="chart">
      <figcaption id={id} className="legend">
        <span className="where">{showX(x[shown] ?? 0)}</span>
        {series.map((s) => (
          <span key={s.name} className={s.tone}>
            <i aria-hidden="true" />
            {s.name} <b>{showY(s.values[shown] ?? 0)}</b>
          </span>
        ))}
      </figcaption>
      <div ref={box}>
        <svg
          width={width}
          height={HEIGHT}
          role="img"
          tabIndex={0}
          aria-label={`${title}. Arrow keys move along the chart.`}
          aria-describedby={id}
          className={onPick ? 'pick' : undefined}
          onPointerMove={(event) => setPointed(nearest(event.clientX))}
          onPointerLeave={() => setPointed(null)}
          onClick={(event) => onPick?.(nearest(event.clientX))}
          onKeyDown={(event) => {
            const by = { ArrowLeft: -1, ArrowRight: 1, Home: -x.length, End: x.length }[event.key]
            if (by) {
              event.preventDefault()
              setPointed(Math.min(x.length - 1, Math.max(0, shown + by)))
            } else if (event.key === 'Enter') onPick?.(shown)
          }}
          onBlur={() => setPointed(null)}
        >
          {marks.map((mark) => (
            <g key={mark} className="grid">
              <line x1={left} x2={width - right} y1={py(mark)} y2={py(mark)} />
              <text x={left - 8} y={py(mark)} dy="0.35em" textAnchor="end">
                {showY(mark)}
              </text>
            </g>
          ))}
          {ticks.map((tick) => (
            <text key={tick.at} x={px(tick.at)} y={HEIGHT - 6} textAnchor="middle">
              {tick.text}
            </text>
          ))}
          {series.map((s) => (
            <g key={s.name} className={s.tone}>
              <path className="line" d={line(s.values, 0, known)} />
              {known < x.length - 1 && <path className="line assumed" d={line(s.values, known, x.length - 1)} />}
            </g>
          ))}
          <line className="cross" x1={px(x[shown] ?? 0)} x2={px(x[shown] ?? 0)} y1={above} y2={HEIGHT - below} />
          {series.map((s) => (
            <circle key={s.name} className={s.tone} cx={px(x[shown] ?? 0)} cy={py(s.values[shown] ?? 0)} r="4.5" />
          ))}
        </svg>
      </div>
      <details>
        <summary>Show as a table</summary>
        <div className="scroll">
          <table>
            <thead>
              <tr>
                <th scope="col" />
                {series.map((s) => (
                  <th key={s.name} scope="col">
                    {s.name}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {x.map((value, i) => (
                <tr key={value}>
                  <th scope="row">{showX(value)}</th>
                  {series.map((s) => (
                    <td key={s.name}>{showY(s.values[i] ?? 0)}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </details>
    </figure>
  )
}
