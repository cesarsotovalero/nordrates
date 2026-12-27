import init, * as wasm from './engine/nordrates'

/** Rates are in percent, amounts in kronor, and dates are texts such as 2026-12-31. */
export interface Leaving {
  amount: number
  rate: number
  amortisation: number
  fixed_from: string
  fixed_until: string
  repaid: string
  /** What rates do after the last month of the data, in points. */
  change: number
}

export interface Left {
  old: number
  new: number
  /** Of the two, the one that the law allows for this loan. */
  allowed: number
  rates: { swap_then: number; swap_now: number; covered_now: number }
  /** The ends of the months whose rates were used. */
  then: string
  now: string
  repaid: string
}

/** Pairs of years and percent. */
export interface Month {
  date: string
  swaps: [number, number][]
  covered: [number, number][]
}

export interface Question {
  market: { name: string; date: string; shape: 'smooth' | 'steps'; quotes: Record<string, number> }
  book: {
    trade: { instrument: string; rate: number; amount: number }[]
    bond: { name: string; coupon: number; maturity: string; amount: number; yield: number }[]
    floater: { name: string; amount: number; spread: number }[]
  }
}

export interface Position {
  name: string
  amount: number
  value: number
  risk: number[]
  fair_rate: number | null
  price: { clean: number; dirty: number; yield: number; duration: number } | null
  /** In hundredths of a percent. */
  spreads: { swap: number; asset_swap: number; curve: number } | null
}

export interface Answer {
  quotes: { name: string; curve: string }[]
  curves: { name: string; points: { date: string; discount: number; zero: number; forward: number }[] }[]
  report: { positions: Position[]; value: number; risk: number[]; hedge: number[] }
}

export const start = init
export const months = (): Month[] => JSON.parse(wasm.months())
export const example = (): Question => JSON.parse(wasm.example())
/** Both throw an error with a message for the reader when a number makes no sense. */
export const leave = (question: Leaving): { left: Left; months: Left[] } => JSON.parse(wasm.leave(JSON.stringify(question)))
export const report = (question: Question): Answer => JSON.parse(wasm.report(JSON.stringify(question)))
