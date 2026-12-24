import { Link } from 'wouter'
import { type CSSProperties, useMemo } from 'react'
import { Lattice } from '../components/Lattice'
import { Footer, Header, usePage } from '../components/Site'
import { useReveal } from '../components/useReveal'
import { useEngine } from '../engine/useEngine'
import { count } from '../format'
import { REPO } from '../links'
import { LiveDemo } from './LiveDemo'

const SIZES = [
  { name: 'Ed25519', signature: 64, key: 32 },
  { name: 'ML-DSA-44', signature: 2420, key: 1312 },
]

/**
 * A field of squares, one for each byte. Drawn as a tiled background so that thousands cost nothing.
 * Both fields fill at the same number of bytes a second.
 */
const Field = ({ bytes, label }: { bytes: number; label: string }) => {
  const columns = 110
  const full = Math.floor(bytes / columns)
  const rest = bytes % columns
  return (
    <svg className="field-dots" style={{ '--rows': Math.ceil(bytes / columns), '--time': `${bytes / 1200}s` } as CSSProperties} viewBox={`0 0 ${columns * 8} ${Math.ceil(bytes / columns) * 8}`} role="img" aria-label={label}>
      <defs><pattern id="byte" width="8" height="8" patternUnits="userSpaceOnUse"><rect x="1.6" y="1.6" width="4.8" height="4.8" /></pattern></defs>
      {full > 0 && <rect width={columns * 8} height={full * 8} fill="url(#byte)" />}
      {rest > 0 && <rect y={full * 8} width={rest * 8} height={8} fill="url(#byte)" />}
    </svg>
  )
}

const COMMANDS = `git clone ${REPO} && cd qvm
cargo run --release -p qvm-cli -- run examples/vault.qvm --trace
cargo test --workspace
cd web && npm install && npm run dev`

export function Home() {
  usePage('QVM')
  const { engine } = useEngine()
  const page = useReveal<HTMLDivElement>()
  const groups = useMemo(() => {
    const all = engine?.describe().instructions ?? []
    return [...new Set(all.map((i) => i.group))].map((group) => ({ group, items: all.filter((i) => i.group === group) }))
  }, [engine])

  return (
    <div className="home" ref={page}>
      <Header />
      <main>
        <section className="hero">
          <Lattice shape="ribbon" className="ribbon" />
          <div className="wrap pitch">
            <h1>The virtual machine for a post{'\u2011'}quantum world.</h1>
            <p>Write, execute and verify smart contracts using post{'\u2011'}quantum cryptography, directly in your browser.</p>
            <div className="actions"><Link href="/playground" className="button">Open the playground</Link><Link href="/playground/guided" className="button quiet">Take the guided run</Link></div>
            <p className="notice">Experimental and not audited. It runs on your device and connects to no network. <Link href="/docs/security">Know the limits</Link></p>
          </div>
          <LiveDemo />
        </section>

        <section className="wrap statement" data-reveal>
          <p>Quantum computers could one day forge the signatures most chains rely on. <span>Replacements exist, but they are far larger and slower to make. QVM lets you find out what that does to a contract.</span></p>
        </section>

        <section className="wrap sizes">
          <div className="split" data-reveal><h2>Every signature, byte for byte</h2><p>One square is one byte. An ML{'\u2011'}DSA{'\u2011'}44 signature is 38 times the size of an Ed25519 one, and it has to be sent and stored with every transaction.</p></div>
          {SIZES.map((s) => (
            <div className="size-row" data-reveal="fill" key={s.name}>
              <div><h3>{s.name}</h3><p><b>{count(s.signature)}</b> byte signature</p><p><b>{count(s.key)}</b> byte public key</p></div>
              <Field bytes={s.signature} label={`${count(s.signature)} squares, one for each byte of an ${s.name} signature`} />
            </div>
          ))}
          <p className="after"><Link href="/benchmarks">Time both schemes on your own device</Link></p>
        </section>

        <section className="band">
          <div className="wrap">
            <h2 data-reveal>A failure leaves nothing behind</h2>
            <ol className="flow" data-reveal="steps">
              <li><h3>Check</h3><p>The sender’s signature, nonce, balance and fuel limit are checked first. A bad signature never reaches the machine.</p></li>
              <li><h3>Run on a copy</h3><p>Instructions act on a copy of the state. Each one costs fuel, so every program ends.</p></li>
              <li><h3>Commit or discard</h3><p>Only HALT replaces the real state with the copy. Anything else throws the copy away.</p></li>
              <li><h3>Write a receipt</h3><p>Either way you get a file that anyone can replay to reach the same result.</p></li>
            </ol>
            <p className="after"><Link href="/playground/guided">Tamper with a payment and watch it happen</Link></p>
          </div>
        </section>

        <section className="wrap">
          <div className="split" data-reveal><h2>{engine ? engine.describe().instructions.length : 'A small set of'} instructions</h2><p>A stack of 256-bit words, a page of memory and lasting state. Small enough to read in one sitting.</p></div>
          <div className="isa" data-reveal>
            {groups.map((g) => (
              <div key={g.group}><h3>{g.group}</h3><ul>{g.items.map((i) => <li key={i.name} title={i.summary}>{i.name}</li>)}</ul></div>
            ))}
          </div>
          <p className="after"><Link href="/docs/instructions">See what each one does</Link></p>
        </section>

        <section className="wrap">
          <h2 data-reveal>What it is, and what it is not</h2>
          <div className="scroll" data-reveal><table className="compare">
            <thead><tr><th /><th scope="col">QVM</th><th scope="col">Solana mainnet</th></tr></thead>
            <tbody>
              <tr><th scope="row">Where it runs</th><td>In this browser tab or your terminal</td><td>On a public validator network</td></tr>
              <tr><th scope="row">Programs</th><td>QVM bytecode</td><td>sBPF bytecode. QVM programs cannot be deployed there</td></tr>
              <tr><th scope="row">Transaction signatures</th><td>Ed25519 or ML-DSA-44</td><td>Ed25519. ML-DSA-44 is proposed and was not live in December 2026</td></tr>
              <tr><th scope="row">Value</th><td>Made-up numbers in a sandbox</td><td>Real funds</td></tr>
              <tr><th scope="row">Assurance</th><td>Tested against NIST vectors. Not audited</td><td>Outside the scope of this project</td></tr>
            </tbody>
          </table></div>
          <p className="after"><Link href="/docs/security">Read the limits in full</Link></p>
        </section>

        <section className="closing">
          <div className="wrap" data-reveal>
            <h2>Run it yourself</h2>
            <p>The same engine works from a terminal.</p>
            <pre className="commands">{COMMANDS}</pre>
            <div className="actions"><Link href="/docs" className="button">Get started</Link><a href={REPO} className="button quiet">View the source</a></div>
          </div>
          <Lattice shape="terrain" className="terrain" />
        </section>
      </main>
      <Footer />
    </div>
  )
}
