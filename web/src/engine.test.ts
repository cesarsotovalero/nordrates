import { readFileSync } from 'node:fs'
import { beforeAll, expect, test } from 'vitest'
import { between } from './Engraving'
import { example, type Leaving, leave, months, report, start } from './engine'
import { about, kronor, later, percent, signed, step } from './format'

beforeAll(async () => {
  await start({ module_or_path: readFileSync(new URL('./engine/nordrates_bg.wasm', import.meta.url)) })
})

const loan: Leaving = { amount: 3e6, rate: 3.91, amortisation: 60_000, fixed_from: '2023-10-31', fixed_until: '2028-10-31', repaid: '2026-11-30', change: 0 }

test('the months of a loan contain the day of the question', () => {
  const { left, months } = leave(loan)
  expect(months).toHaveLength(60)
  expect(months.find((month) => month.repaid === left.repaid)).toEqual(left)
  expect(left.allowed).toBe(left.old)
})

test('rates that fall after the data make it cost more to leave', () => {
  const later = { ...loan, repaid: '2027-06-30' }
  expect(leave({ ...later, change: -2 }).left.new).toBeGreaterThan(leave(later).left.new)
  expect(leave({ ...loan, change: -2 }).left).toEqual(leave(loan).left)
})

test('a mistake is explained', () => {
  expect(() => leave({ ...loan, fixed_from: '1999-01-01' })).toThrow('the rates start on')
  const question = example()
  question.market.quotes['SEK STIBOR-3M 2Y'] = 279
  expect(() => report(question)).toThrow('SEK STIBOR-3M 2Y = 279 is neither a percentage')
})

test('the hedge of a new swap is that swap', () => {
  const question = example()
  question.book = { trade: [{ instrument: 'SEK STIBOR-3M 5Y', rate: 2.907, amount: 1e8 }], bond: [], floater: [] }
  const answer = report(question)
  const hedges = answer.report.hedge.map((amount, i) => [answer.quotes[i]?.name, Math.round(amount / 1e6)] as const).filter(([, amount]) => amount)
  expect(hedges).toEqual([['SEK STIBOR-3M 5Y', -100]])
})

test('all months have all rates', () => {
  for (const month of months()) {
    expect(month.swaps).toHaveLength(10)
    expect(month.covered).toHaveLength(2)
    expect(between(month.swaps, 2.5)).toBeCloseTo(((month.swaps[1]?.[1] ?? 0) + (month.swaps[2]?.[1] ?? 0)) / 2)
  }
})

test('numbers are written for people', () => {
  expect(kronor(-1234567.8)).toBe('−1,234,568')
  expect(signed(12)).toBe('+12')
  expect(signed(0.2)).toBe('0')
  expect(about(41_730)).toBe('41,700')
  expect(about(1_234)).toBe('1,200')
  expect(percent(-0.25)).toBe('−0.25%')
  expect(step(300_000)).toBe(100_000)
  expect(later('2024-02-29', 5)).toBe('2029-02-28')
})
