# Transactions and signatures

## Two schemes

| | Ed25519 | ML-DSA-44 |
| --- | --- | --- |
| Based on | Elliptic curves | Lattices |
| Standard | RFC 8032 | FIPS 204 |
| Public key | 32 bytes | 1,312 bytes |
| Signature | 64 bytes | 2,420 bytes |
| Large quantum computer | Could forge it | Believed to resist |
| Signing the same thing twice | Same signature | Different signature |

ML-DSA mixes fresh randomness into each signature, which is why repeats differ.

## Addresses

An address is a SHA3-256 hash of the scheme and the public key, so both kinds of key have a 32-byte address. A contract's address is a hash of its bytecode.

## What the sender signs

The sender signs the *transaction digest*: a SHA3-256 hash covering the network name `qvm-local`, the scheme, the public key, the nonce, the contract, the amount, the fuel limit and every argument. Changing any of them breaks the signature. The nonce stops a committed transaction from being sent twice.

## Witnesses

A witness is an extra signature that travels with the transaction for the contract to check. It is how a contract asks for a post-quantum signature, or several, no matter how the sender signed.

`VERIFY_PQ` and `VERIFY_ED` take three values and leave 1 or 0:

```qvm
    PUSH 0              ; which witness
    TXHASH              ; what must have been signed
    SGET owner          ; whose signature it must be
    VERIFY_PQ
    REQUIRE             ; stop unless it was valid
```

They leave 0 if there is no such witness, if it uses the other scheme, if it came from a different key or if the signature does not match. They do not trap, so a contract that forgets `REQUIRE` has checked nothing.

## Choosing what is signed

- **`TXHASH`** ties the signature to this one transaction. Use it unless you have a reason not to.
- **`HASH`** ties it to values you choose. The Price feed example does this so that anyone can deliver a price the oracle signed earlier. Such a signature can be used again, so the contract has to prevent that itself. Price feed stores a round number and only accepts a higher one.

The sender's signature does not cover the witnesses. Someone relaying a transaction could remove or damage one, and the contract's check would then fail.

## Example contracts

| File | Shows |
| --- | --- |
| `vault.qvm` | A withdrawal approved by an ML-DSA-44 witness |
| `approval.qvm` | An approval signed earlier, which anyone can deliver once. The [guided run](/playground/guided) uses it |
| `multisig.qvm` | Two of three signers, with a subroutine |
| `migrate.qvm` | Moving control from an Ed25519 key to an ML-DSA-44 key |
| `oracle.qvm` | Data signed separately from the transaction |
| `counter.qvm` | State that carries over between transactions |
| `fibonacci.qvm` | A loop and memory |
| `rollback.qvm` | A failure that undoes a payment |
