import { useEffect, useRef, useState } from 'react'
import { Link } from 'wouter'
import recorded from '../../../docs/benchmarks/native-x86_64-linux.json'
import type { Job } from '../bench.worker'
import { Footer, Header, usePage } from '../components/Site'
import { type Measurement, type Operation, SCHEMES, SCHEME_NAMES } from '../engine'
import { useEngine } from '../engine/useEngine'
import { count, download, micros } from '../format'

const OPERATIONS: [Operation, string, string][] = [
  ['sign', 'Sign', 'One 32-byte digest, with a key that is already loaded'],
  ['verify', 'Verify', 'One signature, reading the public key from bytes each time'],
  ['keygen', 'Make a key', 'From a 32-byte seed'],
  ['transaction', 'Whole transaction', 'Check the signature, run a contract that only halts, commit and write the receipt'],
]
const JOBS: Job[] = [...OPERATIONS.flatMap(([operation]) => SCHEMES.map((scheme) => ({ operation, scheme }))), { operation: 'instruction', scheme: 'ed25519' }]
const BUDGET = 900

interface Environment { browser: string; processors: number; clock: number; isolated: boolean; at: string }

/** The smallest step this browser's clock takes, found by watching it tick. */
function clockStep() {
  let step = Infinity
  for (let i = 0; i < 20; i++) {
    const start = performance.now()
    let now = start
    while (now === start) now = performance.now()
    step = Math.min(step, now - start)
  }
  return step * 1000
}

/** Every sample as a square, and the median as a bar, on one scale for the whole chart. */
function Results({ results, active }: { results: Measurement[]; active?: Job }) {
  const signed = results.filter((r) => r.scheme)
  const max = Math.max(...signed.flatMap((r) => r.samples), 1)
  return (
    <div className="results">
      {OPERATIONS.map(([operation, title, detail]) => {
        const pair = SCHEMES.map((s) => results.find((r) => r.operation === operation && r.scheme === s))
        const ratio = pair[0] && pair[1] ? pair[1].median / pair[0].median : undefined
        return (
          <section key={operation}>
            <header><h3>{title}</h3><p>{detail}</p>{ratio && <p className="ratio">ML-DSA-44 took <b>{ratio >= 10 ? ratio.toFixed(0) : ratio.toFixed(1)}×</b> as long</p>}</header>
            <div>
              {SCHEMES.map((scheme, i) => {
                const r = pair[i]
                const busy = active?.operation === operation && active.scheme === scheme
                return (
                  <div className={`strip ${scheme}`} key={scheme}>
                    <span>{SCHEME_NAMES[scheme]}</span>
                    <div className="track">{r && <>
                      <i className="bar" style={{ width: `${(r.median / max) * 100}%` }} />
                      {r.samples.map((v, j) => <i key={j} className="sample" style={{ left: `${(v / max) * 100}%`, top: `${12 + ((j * 37) % 76)}%` }} />)}
                    </>}</div>
                    <span className="figure" title={r && `Middle 80% of samples: ${micros(r.p10)} to ${micros(r.p90)}`}>{r ? micros(r.median) : busy ? 'Measuring' : '–'}</span>
                  </div>
                )
              })}
            </div>
          </section>
        )
      })}
    </div>
  )
}

export default function Benchmarks() {
  usePage('Benchmarks')
  const { engine, failed } = useEngine()
  const [results, setResults] = useState<Measurement[]>([])
  const [active, setActive] = useState<Job>()
  const [error, setError] = useState<string>()
  const [environment, setEnvironment] = useState<Environment>()
  const worker = useRef<Worker>(null)
  const stop = () => { worker.current?.terminate(); worker.current = null; setActive(undefined) }
  useEffect(() => stop, [])

  const run = () => {
    stop()
    setResults([])
    setError(undefined)
    setEnvironment({ browser: navigator.userAgent, processors: navigator.hardwareConcurrency, clock: clockStep(), isolated: crossOriginIsolated, at: new Date().toISOString() })
    setActive(JOBS[0])
    const w = new Worker(new URL('../bench.worker.ts', import.meta.url), { type: 'module' })
    worker.current = w
    w.onmessage = ({ data }) => {
      if (data.type === 'start') setActive(data.job)
      if (data.type === 'result') setResults((r) => [...r, data.result])
      if (data.type === 'error') setError(data.message)
      if (data.type === 'done' || data.type === 'error') stop()
    }
    w.postMessage({ jobs: JOBS, budget: BUDGET })
    w.onerror = (e) => { setError(e.message || 'the benchmark could not start'); stop() }
  }
  const instruction = results.find((r) => r.operation === 'instruction')
  const complete = !active && results.length === JOBS.length
  const native = recorded.results as Measurement[]

  return (
    <>
      <Header />
      <main className="wrap bench">
        <div className="page-head">
          <h1>Benchmarks</h1>
          <p>Nothing on this chart is filled in ahead of time. Press the button and this device times both schemes, using the same compiled code as the playground.</p>
          <div className="actions">
            {active ? <button className="button" onClick={stop}>Stop</button> : <button className="button" onClick={run} disabled={!engine}>{results.length ? 'Measure again' : 'Measure on this device'}</button>}
            {complete && environment && <button className="button quiet" onClick={() => download('qvm-benchmark.json', JSON.stringify({ engine: engine?.describe().engine, environment, results }, null, 2))}>Download the raw numbers</button>}
            <span className="hint" role="status">{failed ? 'This browser could not load the engine.' : active ? `${results.length} of ${JOBS.length} done` : results.length ? '' : 'Takes about ten seconds'}</span>
          </div>
          {error && <p className="verdict failed">The benchmark stopped: {error}</p>}
        </div>

        <Results results={results} active={active} />
        <p className="caption">Bars show the median of 40 samples and squares show the samples, all on one scale. Signing with ML-DSA varies because it retries until a signature meets the standard’s limits.</p>
        {instruction && <p className="caption">A simple instruction such as SUB or DUP took about <b>{micros(instruction.median)}</b>.</p>}
        {environment && <p className="caption">Measured {new Date(environment.at).toLocaleString()} in a background worker. This browser’s clock moves in steps of about {environment.clock.toFixed(environment.clock < 10 ? 1 : 0)} µs, so each sample averages many operations. {environment.browser}</p>}

        <section>
          <h2>Size</h2>
          <div className="scroll"><table>
            <thead><tr><th /><th scope="col">Public key</th><th scope="col">Signature</th><th scope="col">Both, sent with every transaction</th></tr></thead>
            <tbody>{(engine?.describe().schemes ?? []).map((s) => <tr key={s.scheme}><th scope="row">{SCHEME_NAMES[s.scheme]}</th><td>{count(s.publicKey)} bytes</td><td>{count(s.signature)} bytes</td><td>{count(s.publicKey + s.signature)} bytes</td></tr>)}</tbody>
          </table></div>
        </section>

        <section>
          <h2>Outside the browser</h2>
          <p>One recorded run of <code>qvm bench</code>, compiled natively on an x86-64 Linux computer on 23 December 2026. Other programs were running, so treat it as an example and not a reference.</p>
          <div className="scroll"><table>
            <thead><tr><th scope="col">Operation</th><th scope="col">Ed25519</th><th scope="col">ML-DSA-44</th><th scope="col">Ratio</th></tr></thead>
            <tbody>{OPERATIONS.map(([operation, title]) => {
              const [a, b] = SCHEMES.map((s) => native.find((r) => r.operation === operation && r.scheme === s)!)
              return <tr key={operation}><th scope="row">{title}</th><td>{micros(a.median)}</td><td>{micros(b.median)}</td><td>{(b.median / a.median).toFixed(1)}×</td></tr>
            })}</tbody>
          </table></div>
          <p className="after"><Link href="/docs/benchmarks">How these are measured</Link></p>
        </section>
      </main>
      <Footer />
    </>
  )
}
