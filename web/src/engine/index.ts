// Types and a thin wrapper for the WebAssembly engine. The Rust side speaks JSON.
import init, * as wasm from './pkg/qvm.js'

export type Scheme = 'ed25519' | 'ml-dsa-44'
export const SCHEMES: Scheme[] = ['ed25519', 'ml-dsa-44']
export const SCHEME_NAMES: Record<Scheme, string> = { ed25519: 'Ed25519', 'ml-dsa-44': 'ML-DSA-44' }

export interface AccountSetup { name: string; scheme: Scheme; balance: string }
/** `signature` attaches one made earlier, as hex, instead of making a new one. */
export interface WitnessRequest { by: string; over?: string[]; signature?: string }
export interface TransactionRequest { from: string; value: string; args: string[]; fuelLimit: number; witnesses: WitnessRequest[] }
export interface Scenario { accounts: AccountSetup[]; contractBalance: string; transaction: TransactionRequest }
export type Tamper = 'none' | 'signature' | 'witness' | 'value' | 'argument'

export interface Diagnostic { line: number; column: number; length: number; message: string }
export interface Listing { pc: number; line: number; text: string }
export interface Deployed { contract: string; bytecode: string; disassembly: Listing[]; slots: { name: string; slot: string; initial: string }[] }
export interface TraceEntry { step: number; pc: number; line: number; text: string; fuel: number; note: string | null }
export interface Cell { name: string | null; key: string; committed: string; pending: string }
export interface Holder { name: string; scheme: Scheme | null; address: string; nonce: number; committed: string; pending: string }
export type RunStatus = 'idle' | 'running' | 'committed' | 'reverted' | 'rejected'
export interface View {
  status: RunStatus; message: string | null; pc: number; line: number | null; steps: number
  fuelUsed: number; fuelLimit: number; stack: string[]; memory: string[]; calls: number[]; events: string[][]
  state: Cell[]; accounts: Holder[]; stateRoot: string; trace: TraceEntry[]
}
export interface Receipt {
  id: string; engine: string; network: string
  outcome: { status: 'committed' } | { status: 'reverted'; reason: string; message: string; pc: number } | { status: 'rejected'; reason: string; message: string }
  fuelUsed: number; steps: number; events: string[][]; transactionDigest: string; transactionBytes: number
  stateRootBefore: string; stateRootAfter: string; bytecode: string
  signedTransaction: { transaction: { scheme: Scheme; publicKey: string; fuelLimit: number }; signature: string; witnesses: { scheme: Scheme; publicKey: string; signature: string }[] }
}
export interface Check { name: string; ok: boolean }
export interface Key { scheme: Scheme; seed: string; publicKey: string; address: string }
export type Operation = 'keygen' | 'sign' | 'verify' | 'transaction' | 'instruction'
/** Times are microseconds per operation. */
export interface Measurement { operation: Operation; scheme: Scheme | null; batch: number; median: number; p10: number; p90: number; samples: number[] }
export interface Spec {
  code: number; name: string; group: string; shorthand: boolean; fuel: number; before: string; after: string; summary: string
  operand: { kind: 'none' | 'word' | 'label' } | { kind: 'small'; min: number; max: number }
}
export interface Description {
  engine: string; instructions: Spec[]; schemes: { scheme: Scheme; publicKey: number; signature: number }[]
  limits: Record<'instructions' | 'stack' | 'memory' | 'calls' | 'events' | 'steps' | 'fuel' | 'args' | 'witnesses' | 'slots', number>
}

type Result<T> = { ok: true; value: T } | { ok: false; errors: Diagnostic[] }

export class Session {
  #inner = new wasm.Session()
  /** Assembles and deploys to a fresh world. Setup problems are reported on line 0. */
  deploy = (source: string, scenario: Scenario): Result<Deployed> => JSON.parse(this.#inner.deploy(source, JSON.stringify(scenario)))
  /** Signs and starts a transaction. Throws if the request itself makes no sense. */
  begin = (request: TransactionRequest, tamper: Tamper) => this.#inner.begin(JSON.stringify(request), tamper)
  /** Returns true if it stopped at a breakpoint. */
  step = (count: number, breakpoints: number[] = []) => this.#inner.step(count, new Uint32Array(breakpoints))
  clear = () => this.#inner.clear()
  reset = () => this.#inner.reset()
  view = (): View => JSON.parse(this.#inner.view())
  /** The receipt exactly as the engine wrote it. */
  receipt = (): string | undefined => this.#inner.receipt()
}

export const fromHex = (hex: string) => Uint8Array.from(hex.match(/../g) ?? [], (b) => parseInt(b, 16))
export const toHex = (data: Uint8Array) => Array.from(data, (b) => b.toString(16).padStart(2, '0')).join('')

const engine = {
  session: () => new Session(),
  check: (source: string, names: string[]): Result<null> => JSON.parse(wasm.check(source, names)),
  describe: (): Description => JSON.parse(wasm.describe()),
  keygen: (scheme: Scheme): Key => JSON.parse(wasm.keygen(scheme)),
  sign: (key: Key, message: Uint8Array) => wasm.sign(key.scheme, fromHex(key.seed), message),
  verify: (key: Key, message: Uint8Array, signature: Uint8Array) => wasm.verify(key.scheme, fromHex(key.publicKey), message, signature),
  replay: (receipt: string): Check[] => JSON.parse(wasm.replayReceipt(receipt)),
  bench: (operation: Operation, scheme: Scheme, budget: number): Measurement => JSON.parse(wasm.bench(operation, scheme, budget)),
}
export type Engine = typeof engine

let loading: Promise<Engine> | undefined
export const loadEngine = () => (loading ??= init().then(() => engine))
