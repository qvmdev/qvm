import { useMemo, useState } from 'react'
import { type Engine, type Key, SCHEMES, SCHEME_NAMES, type Scheme, toHex } from '../engine'
import { count } from '../format'
import { Bytes } from './Bytes'

const FIELDS = [['from', 'From'], ['to', 'To'], ['amount', 'Amount'], ['nonce', 'Nonce'], ['memo', 'Memo']] as const
type Transfer = Record<(typeof FIELDS)[number][0], string>
const START: Transfer = { from: 'alice', to: 'bob', amount: '250', nonce: '7', memo: 'rent' }

interface Signed { signature: Uint8Array; original: Uint8Array; message: string; key: Key }

function Column({ engine, scheme, message }: { engine: Engine; scheme: Scheme; message: string }) {
  const [key, setKey] = useState(() => engine.keygen(scheme))
  const [signed, setSigned] = useState<Signed>()
  const [showSeed, setShowSeed] = useState(false)
  const [copied, setCopied] = useState(false)
  const sizes = useMemo(() => engine.describe().schemes.find((s) => s.scheme === scheme)!, [engine, scheme])
  const encoded = useMemo(() => new TextEncoder().encode(message), [message])
  // Checked again on every edit, against the current message and the current key.
  const valid = useMemo(() => !!signed && engine.verify(key, encoded, signed.signature), [engine, key, encoded, signed])

  const sign = () => {
    const signature = engine.sign(key, encoded)
    setSigned({ signature, original: signature.slice(), message, key })
  }
  const flip = (i: number) => setSigned((s) => {
    if (!s) return s
    const signature = s.signature.slice()
    signature[i] ^= 1
    return { ...s, signature }
  })
  const damaged = signed ? signed.signature.filter((b, i) => b !== signed.original[i]).length : 0
  const reasons = signed ? [
    signed.message !== message && 'the message changed after signing',
    signed.key.publicKey !== key.publicKey && 'this is a different key',
    damaged > 0 && `${damaged} byte${damaged > 1 ? 's' : ''} of the signature changed`,
  ].filter(Boolean) : []

  return (
    <section className="lab-column" aria-label={SCHEME_NAMES[scheme]}>
      <header><h2>{SCHEME_NAMES[scheme]}</h2><p>{scheme === 'ed25519' ? 'Elliptic curve. A large quantum computer could forge it.' : 'Lattice based, FIPS 204. Designed to resist quantum attack.'}</p></header>

      <div className="lab-step">
        <div className="row-head"><h3>Key</h3><button className="text" onClick={() => { setKey(engine.keygen(scheme)); setShowSeed(false) }}>Generate a new key</button></div>
        <p className="hex clip" title="Public key">{key.publicKey}</p>
        <p className="hint">Public key, {count(sizes.publicKey)} bytes. <button className="text" onClick={() => setShowSeed(!showSeed)}>{showSeed ? 'Hide the secret seed' : 'Show the secret seed'}</button></p>
        {showSeed && <p className="hex">{key.seed}</p>}
      </div>

      <div className="lab-step">
        <div className="row-head"><h3>Signature</h3>
          {signed && <button className="text" onClick={async () => { await navigator.clipboard.writeText(toHex(signed.signature)); setCopied(true); setTimeout(() => setCopied(false), 1500) }}>{copied ? 'Copied' : 'Copy hex'}</button>}
        </div>
        <button className="button small" onClick={sign}>{signed ? 'Sign again' : 'Sign the message'}</button>
        {signed && <>
          <Bytes data={signed.signature} original={signed.original} onFlip={flip} label={`${SCHEME_NAMES[scheme]} signature`} />
          <p className="hint">{count(sizes.signature)} bytes, one square each. Click a square to flip a bit.{' '}
            {damaged > 0 && <button className="text" onClick={() => setSigned({ ...signed, signature: signed.original.slice() })}>Undo the damage</button>}</p>
        </>}
      </div>

      <p className={!signed ? 'lab-result' : valid ? 'lab-result committed' : 'lab-result failed'} role="status">
        {!signed ? 'Nothing signed yet' : valid ? 'Valid signature' : `Not valid${reasons.length ? `: ${reasons.join(', and ')}` : ''}`}
      </p>
    </section>
  )
}

export function Lab({ engine }: { engine: Engine }) {
  const [mode, setMode] = useState<'transfer' | 'text'>('transfer')
  const [text, setText] = useState('Hello from QVM')
  const [transfer, setTransfer] = useState(START)
  const message = mode === 'text' ? text : JSON.stringify(transfer)
  return (
    <main className="lab">
      <section className="lab-message">
        <div>
          <h1>Cryptography lab</h1>
          <p>Sign the same message with both schemes, then change it. Each signature is checked again as you type, by the same code the virtual machine uses.</p>
        </div>
        <div>
          <div className="segments" role="group" aria-label="What to sign">
            <button aria-pressed={mode === 'transfer'} onClick={() => setMode('transfer')}>A transfer</button>
            <button aria-pressed={mode === 'text'} onClick={() => setMode('text')}>Any text</button>
          </div>
          {mode === 'text' ? <textarea aria-label="Message" rows={3} maxLength={5000} value={text} onChange={(e) => setText(e.target.value)} /> : (
            <div className="transfer">
              {FIELDS.map(([id, label]) => <label key={id}><span>{label}</span><input value={transfer[id]} maxLength={200} onChange={(e) => setTransfer({ ...transfer, [id]: e.target.value })} /></label>)}
            </div>
          )}
          <p className="hint">Bytes to sign: <code>{message || '(empty)'}</code></p>
        </div>
      </section>
      <div className="lab-columns">{SCHEMES.map((s) => <Column key={s} engine={engine} scheme={s} message={message} />)}</div>
      <p className="hint lab-note">Keys live in this tab and are gone when you close it. Do not use them for anything real.</p>
    </main>
  )
}
