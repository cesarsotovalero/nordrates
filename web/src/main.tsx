import '@fontsource-variable/hedvig-letters-serif/standard.css'
import '@fontsource-variable/instrument-sans'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { example, months, start } from './engine'
import { Leave } from './Leave'
import { Market } from './Market'
import './style.css'

const REPOSITORY = 'https://github.com/cesarsotovalero/nordrates'

function Page() {
  return (
    <>
      <header>
        <a className="name" href="./">
          <img src="./mark.svg" alt="" width="32" height="32" />
          nordrates
        </a>
        <nav>
          <a href={`${REPOSITORY}/blob/main/docs/mortgages.md`}>The two rules</a>
          <a href={`${REPOSITORY}/blob/main/docs/architecture.md`}>How it works</a>
          <a href={REPOSITORY}>Source code</a>
        </nav>
      </header>
      <main>
        <Leave months={months()} />
        <Market start={example()} />
        <section className="code">
          <h2>The same from Python or a terminal</h2>
          <pre>
            <code>{`from nordrates import Market

market = Market(open("examples/sweden.toml").read())
market.fair_rate("SEK STIBOR-3M 7Y")
market.report(open("examples/book.toml").read())`}</code>
          </pre>
          <pre>
            <code>{`nordrates mortgage --amount 3000000 --rate 3.91 \\
  --from 2023-10-31 --until 2028-10-31 --leave 2026-11-30
nordrates price examples/sweden.toml examples/book.toml`}</code>
          </pre>
        </section>
      </main>
      <footer>
        <p>
          The cost of leaving is an estimate with rates at the end of a month. The law asks for an average of 20 trading days, so ask your bank for the exact amount. Nothing here is financial
          advice, and nothing leaves your browser.
        </p>
        <p>
          Swap rates are derived from data of <a href="https://www.eiopa.europa.eu/tools-and-data/risk-free-interest-rate-term-structures_en">EIOPA</a>, and rates of covered bonds are from{' '}
          <a href="https://www.riksbank.se/en-gb/statistics/interest-rates-and-exchange-rates/">Sveriges Riksbank</a>. This page has been drafted using material downloaded from the EIOPA website.
          EIOPA does not endorse this publication and in no way is liable for copyright or other intellectual property rights infringements nor for any damages caused to third parties through this
          publication.
        </p>
      </footer>
    </>
  )
}

const root = createRoot(document.getElementById('root')!)
start().then(
  () =>
    root.render(
      <StrictMode>
        <Page />
      </StrictMode>,
    ),
  (error) => root.render(<p className="mistake">The page could not start: {String(error)}</p>),
)
