// The compiled WebAssembly package that the site ships, run under Node.
import assert from 'node:assert/strict'
import crypto from 'node:crypto'
import { readFileSync, readdirSync } from 'node:fs'
import { test } from 'node:test'
import init, * as qvm from '../src/engine/pkg/qvm.js'

const at = (path) => new URL(path, import.meta.url)
const read = (path) => readFileSync(at(path), 'utf8')
await init({ module_or_path: readFileSync(at('../src/engine/pkg/qvm_bg.wasm')) })
const bytes = (hex) => Uint8Array.from(Buffer.from(hex, 'hex'))
const message = new TextEncoder().encode('pay bob 250')

function run(name, tamper = 'none') {
  const session = new qvm.Session()
  const scenario = read(`../../examples/${name}.json`)
  assert.equal(JSON.parse(session.deploy(read(`../../examples/${name}.qvm`), scenario)).ok, true)
  const before = JSON.parse(session.view())
  session.begin(JSON.stringify(JSON.parse(scenario).transaction), tamper)
  session.step(1_000_000, new Uint32Array())
  return { session, before, view: JSON.parse(session.view()), receipt: session.receipt() }
}

test('every example runs, and its receipt replays', () => {
  const names = readdirSync(at('../../examples')).filter((f) => f.endsWith('.qvm')).map((f) => f.slice(0, -4))
  assert.equal(names.length, 7)
  for (const name of names) {
    const { view, receipt } = run(name)
    assert.equal(view.status, name === 'rollback' ? 'reverted' : 'committed', name)
    assert.ok(JSON.parse(qvm.replayReceipt(receipt)).every((c) => c.ok), name)
  }
})

test('tampered transactions leave the state root alone', () => {
  for (const [tamper, status] of [['signature', 'rejected'], ['argument', 'rejected'], ['value', 'rejected'], ['witness', 'reverted']]) {
    const { before, view } = run('vault', tamper)
    assert.deepEqual([view.status, view.stateRoot], [status, before.stateRoot], tamper)
  }
})

test('an edited receipt does not replay', () => {
  const receipt = JSON.parse(run('vault').receipt)
  receipt.fuelUsed -= 1
  assert.ok(JSON.parse(qvm.replayReceipt(JSON.stringify(receipt))).some((c) => !c.ok))
  assert.throws(() => qvm.replayReceipt('{}'), /not a QVM receipt/)
})

test('bad input is an error and not a crash', () => {
  const session = new qvm.Session()
  assert.throws(() => session.begin('{}', 'none'))
  assert.throws(() => session.deploy('HALT', 'nonsense'))
  assert.throws(() => qvm.keygen('rsa'))
  assert.throws(() => qvm.sign('ed25519', new Uint8Array(5), message))
  assert.equal(qvm.verify('ml-dsa-44', new Uint8Array(3), message, new Uint8Array(0)), false)
  assert.equal(JSON.parse(qvm.check('PUSH @bob\nNOPE', ['bob'])).errors.length, 1)
  assert.equal(JSON.parse(session.view()).status, 'idle')
})

// SubjectPublicKeyInfo headers for the two key types.
const PREFIX = { ed25519: '302a300506032b6570032100', 'ml-dsa-44': '30820532300b06096086480165030403110382052100' }
for (const scheme of ['ed25519', 'ml-dsa-44']) {
  const supported = scheme === 'ed25519' || hasMlDsa()
  test(`${scheme} agrees with OpenSSL in both directions`, { skip: !supported && 'this Node has no ML-DSA' }, () => {
    const key = JSON.parse(qvm.keygen(scheme))
    const theirs = crypto.createPublicKey({ key: Buffer.from(PREFIX[scheme] + key.publicKey, 'hex'), format: 'der', type: 'spki' })
    const signature = qvm.sign(scheme, bytes(key.seed), message)
    assert.equal(crypto.verify(null, message, theirs, signature), true)
    signature[5] ^= 1
    assert.equal(crypto.verify(null, message, theirs, signature), false)

    const pair = crypto.generateKeyPairSync(scheme)
    const raw = pair.publicKey.export({ format: 'der', type: 'spki' }).subarray(PREFIX[scheme].length / 2)
    const back = crypto.sign(null, message, pair.privateKey)
    assert.equal(qvm.verify(scheme, raw, message, back), true)
    assert.equal(qvm.verify(scheme, raw, new TextEncoder().encode('pay bob 251'), back), false)
  })
}
function hasMlDsa() {
  try { return !!crypto.generateKeyPairSync('ml-dsa-44') } catch { return false }
}

test('benchmarks return real samples', () => {
  const m = JSON.parse(qvm.bench('verify', 'ml-dsa-44', 60))
  assert.equal(m.samples.length, 40)
  assert.ok(m.median > 0 && m.samples.every((s) => s > 0) && new Set(m.samples).size > 1)
})
