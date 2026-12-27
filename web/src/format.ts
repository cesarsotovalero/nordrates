const MINUS = '−'

/** Whole kronor. */
export const kronor = (value: number) => {
  const whole = Math.round(value)
  return (whole < 0 ? MINUS : '') + Math.abs(whole).toLocaleString('en-US')
}

export const signed = (value: number) => (Math.round(value) > 0 ? '+' : '') + kronor(value)

/** An estimate has no use for more than three digits. */
export function about(value: number): string {
  const unit = 10 ** Math.max(2, Math.floor(Math.log10(Math.max(1, value))) - 2)
  return kronor(Math.round(value / unit) * unit)
}

export const percent = (value: number, digits = 2) => `${value.toFixed(digits)}%`.replace('-', MINUS)

const DAY = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' })
const MONTH = new Intl.DateTimeFormat('en-GB', { month: 'long', year: 'numeric', timeZone: 'UTC' })
export const day = (date: string) => DAY.format(new Date(date))
export const month = (date: string) => MONTH.format(new Date(date))

/** Days since 1970, for the axis of a chart. */
export const days = (date: string) => Date.parse(date) / 86_400_000

export const isoDay = (days: number) => new Date(days * 86_400_000).toISOString().slice(0, 10)

/** The same day some years later. */
export function later(date: string, years: number): string {
  const [year = '', month = '', day = ''] = date.split('-')
  const to = `${Number(year) + years}`
  const last = new Date(Date.UTC(Number(to), Number(month), 0)).getUTCDate()
  return `${to}-${month}-${String(Math.min(Number(day), last)).padStart(2, '0')}`
}

/** A round step for about `count` marks on an axis. */
export function step(range: number, count = 4): number {
  const rough = range / count
  const power = 10 ** Math.floor(Math.log10(rough))
  const factor = [1, 2, 2.5, 5, 10].find((factor) => factor * power >= rough) ?? 10
  return factor * power
}
