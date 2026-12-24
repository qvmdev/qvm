import { useEffect, useMemo, useRef, useState } from 'react'
import { type Engine, type Key, SCHEMES, SCHEME_NAMES, type Scheme, toHex } from '../engine'
import { count } from '../format'

const FIELDS = [['from', 'From'], ['to', 'To'], ['amount', 'Amount'], ['nonce', 'Nonce'], ['memo', 'Memo']] as const
type Transfer = Record<(typeof FIELDS)[number][0], string>
const START: Transfer = { from: 'alice', to: 'bob', amount: '250', nonce: '7', memo: 'rent' }

interface Signed { signature: Uint8Array; original: Uint8Array; message: string; key: Key }

/** Every byte is one square, darker for higher values. Selecting one flips its lowest bit. */
function Bytes({ data, original, onFlip, label }: { data: Uint8Array; original: Uint8Array; onFlip: (i: number) => void; label: string }) {
  const ref = useRef<HTMLCanvasElement>(null)
  const [at, setAt] = useState(0)
  const [width, setWidth] = useState(0)
  const cell = data.length > 500 ? 10 : 18
  const columns = Math.max(1, Math.floor(width / cell))
  const rows = Math.ceil(data.length / columns)
  useEffect(() => {
    const observer = new ResizeObserver(([e]) => setWidth(Math.floor(e.contentRect.width)))
    if (ref.current?.parentElement) observer.observe(ref.current.parentElement)
    return () => observer.disconnect()
  }, [])
  useEffect(() => {
    const canvas = ref.current
    const ctx = canvas?.getContext('2d')
    if (!canvas || !ctx || !width) return
    const ratio = Math.min(2, devicePixelRatio)
    canvas.width = columns * cell * ratio
    canvas.height = rows * cell * ratio
    ctx.scale(ratio, ratio)
    const style = getComputedStyle(canvas)
    const [ink, bad] = [style.color, style.getPropertyValue('--bad')]
    data.forEach((byte, i) => {
      const changed = byte !== original[i]
      const size = changed ? cell - 1 : 1.5 + (byte / 255) * (cell - 3.5)
      const [x, y] = [(i % columns) * cell, Math.floor(i / columns) * cell]
      ctx.fillStyle = changed ? bad : ink
      ctx.fillRect(x + (cell - size) / 2, y + (cell - size) / 2, size, size)
      if (i === at && document.activeElement === canvas) { ctx.strokeStyle = ink; ctx.strokeRect(x + 0.5, y + 0.5, cell - 1, cell - 1) }
    })
  }, [data, original, width, columns, rows, cell, at])
  const move = (by: number) => setAt((i) => Math.min(data.length - 1, Math.max(0, i + by)))
  return (
    <div>
      <canvas ref={ref} className="bytes" style={{ width: columns * cell, height: rows * cell }} tabIndex={0} role="application"
        aria-label={`${label}. Arrow keys move between bytes, Enter flips a bit. Byte ${at + 1} of ${data.length} is ${data[at]}.`}
        onFocus={() => setAt((i) => i)}
        onPointerDown={(e) => {
          const box = e.currentTarget.getBoundingClientRect()
          const i = Math.floor((e.clientY - box.top) / cell) * columns + Math.floor((e.clientX - box.left) / cell)
          if (i >= 0 && i < data.length) { setAt(i); onFlip(i) }
        }}
        onKeyDown={(e) => {
          const by = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -columns, ArrowDown: columns }[e.key]
          if (by) { e.preventDefault(); move(by) }
          if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); onFlip(at) }
        }} />
    </div>
  )
}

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
