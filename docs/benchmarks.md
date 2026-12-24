# How benchmarks work

The [benchmark page](/benchmarks) and `qvm bench` run the same Rust code. Neither has built-in or expected results. The page shows nothing until your device has measured it.

## What is timed

| Operation | Includes |
| --- | --- |
| Sign | Signing a 32-byte digest with a key that is already loaded. The digest is new each time |
| Verify | Decoding the public key and checking one signature |
| Make a key | Deriving the key pair from a 32-byte seed |
| Whole transaction | Copying the state, checking the sender's signature, running a contract that only halts, committing, and building the receipt |
| Instruction | The average over a loop of `PUSH`, `SUB`, `DUP` and `JUMPIF` |

## How

Browser clocks are deliberately coarse, so timing one operation would mostly measure the clock. Each sample therefore times a batch. The batch size doubles until a batch takes long enough, those warm-up runs are thrown away, and 40 samples follow. The page reports the median and draws all 40.

In the browser this happens in a background worker. The site sends the headers that allow a finer clock, and the page shows the step it found.

## Reading the results

- **Signing with ML-DSA varies.** It retries until a signature meets the standard's limits, so some messages take several times longer than others.
- **WebAssembly is slower than native code.** It is about twice as slow here for most operations.
- **Other programs disturb the result.** So do battery saving and heat. Measure more than once.
- **These are portable builds.** Neither uses hand-written vector code for ML-DSA. An optimised library would be faster, so do not read this as the speed limit of either scheme.

## How fuel relates to time

Fuel prices were set by hand from measurements on one x86-64 computer, in December 2026. A simple instruction costs about 3 fuel. A signature check was priced so that fuel follows time:

| | Native | WebAssembly | Fuel |
| --- | --- | --- | --- |
| Simple instruction | 0.013 µs | 0.016 µs | about 3 |
| Ed25519 check | 35 µs | 96 µs | 12,000 |
| ML-DSA-44 check | 84 µs | 176 µs | 24,000 |

They are a round compromise between the two builds. On your device the match will be different, and the prices do not change to follow it.
