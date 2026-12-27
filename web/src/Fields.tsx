import { type CSSProperties, useState } from 'react'

const width = (text: string) => ({ '--length': `${text.length + 0.6}ch` }) as CSSProperties

interface NumberProps {
  label: string
  value: number
  onChange: (value: number) => void
  step?: number
  min?: number
  max?: number
  unit?: string
  /** Decimals that are always shown. */
  digits?: number
}

export function NumberField({ label, value, onChange, step = 1, min, max, unit = '', digits }: NumberProps) {
  // What is being typed, such as nothing at all, until the field is left.
  const [typed, setTyped] = useState<string | null>(null)
  const shown = typed ?? value.toLocaleString('en-US', { minimumFractionDigits: digits, maximumFractionDigits: 6 }).replace('-', '−')
  /** The number in a text, or nothing when it is not one that the field takes. */
  const read = (text: string) => {
    const number = Number(text.replaceAll(/[,\s]/g, '').replace('−', '-'))
    return text.trim() && number >= (min ?? -Infinity) && number <= (max ?? Infinity) ? number : undefined
  }
  const move = (by: number) => {
    const next = Number((value + by * step).toFixed(6))
    setTyped(null)
    onChange(Math.min(max ?? Infinity, Math.max(min ?? -Infinity, next)))
  }
  return (
    <span className="field">
      <input
        type="text"
        inputMode={min !== undefined && min >= 0 ? 'decimal' : 'text'}
        role="spinbutton"
        aria-label={label}
        aria-valuenow={value}
        aria-valuemin={min}
        aria-valuemax={max}
        aria-invalid={typed !== null && read(typed) === undefined}
        value={shown}
        style={width(shown)}
        onFocus={(event) => event.target.select()}
        onChange={(event) => {
          setTyped(event.target.value)
          const number = read(event.target.value)
          if (number !== undefined) onChange(number)
        }}
        onKeyDown={(event) => {
          const by = { ArrowUp: 1, ArrowDown: -1 }[event.key]
          if (by) {
            event.preventDefault()
            move(by)
          }
        }}
        onBlur={() => setTyped(null)}
      />
      {unit}
    </span>
  )
}

export function DateField({ label, value, onChange, min, max }: { label: string; value: string; onChange: (value: string) => void; min: string; max: string }) {
  const [typed, setTyped] = useState<string | null>(null)
  return (
    <input
      className="date"
      type="date"
      aria-label={label}
      min={min}
      max={max}
      value={typed ?? value}
      onChange={(event) => {
        setTyped(event.target.value)
        // While a year is typed, the field has dates such as 0002-12-31.
        if (event.target.value >= min && event.target.value <= max) onChange(event.target.value)
      }}
      onBlur={() => setTyped(null)}
    />
  )
}
