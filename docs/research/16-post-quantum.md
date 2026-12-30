# 16 Post-quantum cryptography

Research date: 2026-12-30. Benchmark figures come from a vendor blog and are labelled as such.

## 1. Key findings

- **Three NIST standards are final.** FIPS 203 (ML-KEM, key encapsulation), FIPS 204 (ML-DSA, lattice signatures) and FIPS 205 (SLH-DSA, hash-based signatures). All three NIST pages show a publication date of 2024-08-13.
- **FIPS 203 has a pending correction.** NIST's page carries a planning note dated 2025-11-17: an issue "will be corrected in a future update/revision". I did not read the errata spreadsheet, so its scope is UNVERIFIED.
- **Backups are not final.** NIST selected HQC on 2025-03-11 as a backup KEM. It planned a draft "in about a year" and a final standard in 2027. Whether the draft has appeared is UNVERIFIED. A secondary source citing NIST IR 8547 (October 2026) says NIST "is developing" FN-DSA (Falcon, FIPS 206), so it is not final.
- **NIST says ML-KEM remains the recommended choice** for general encryption (NIST news item, March 2025).
- **Rust support exists but is young and unaudited.** The READMEs of `ml-kem` and `ml-dsa` and the docs.rs page of `slh-dsa` all say the code "has never been independently audited".
- **Transport is ahead of signatures.** Per the rustls 0.24.0-dev.4 docs, hybrid X25519MLKEM768 is available with the aws-lc-rs provider and set as the highest-priority key exchange. The rest of that sentence was cut off in my read.
- **WASM and browser paths exist.** Cloudflare Workers Web Crypto supports ML-KEM-768/1024 and ML-DSA-44/65/87 behind an opt-in compatibility flag. `mlkem-wasm` is a beta stopgap.

## 2. Numbers

**Crates (crates.io API, fetched 2026-12-30):**

| Crate | Latest | Updated | Downloads, recent window |
|---|---|---|---|
| `ml-kem` | 0.3.8 | 2026-12-12 | 19.58M |
| `ml-dsa` | 0.1.3 | 2026-12-09 | 10.03M |
| `slh-dsa` | 0.2.0 | 2026-12-03 | 1.97M |

The API field is `recent_downloads`; I did not confirm its window length, so treat it as relative popularity only.

**Sizes in bytes** (guptadeepak.com, page dated 2026-11-15, citing FIPS tables; the QNSQY post lists the same values):

| Scheme | Public key | Secret key | Signature / ciphertext |
|---|---|---|---|
| ML-KEM-768 | 1,184 | 2,400 | 1,088 ciphertext |
| ML-DSA-44 | 1,312 | 2,560 | 2,420 |
| ML-DSA-65 | 1,952 | 4,032 | 3,309 |
| SLH-DSA-128s | 32 | 64 | 7,856 |
| SLH-DSA-128f | 32 | 64 | 17,088 |

SLH-DSA signatures run from 7,856 to 49,856 bytes across parameter sets. Falcon-512 signatures are 666 bytes in the sizes source and 651 in the benchmark post; the discrepancy is unresolved.

**Speed (QNSQY blog, vendor-run, AMD Ryzen 7 7735HS, Rust 1.95.0, medians).** The page carries 2026-07-30 and a 2026-08-20 update that it calls "current numbers". Which run these tables come from is UNVERIFIED, so treat them as indicative.

| Scheme | Keygen | Sign / encap | Verify / decap |
|---|---|---|---|
| ML-KEM-768 | 73.6 us | 76.8 us | 83.5 us |
| ML-DSA-44 | 229.5 us | 261.5 us | 168.5 us |
| ML-DSA-65 | 377.4 us | 869.3 us | 272.4 us |
| SLH-DSA-128s | 36.071 ms | 278.433 ms | 266.7 us |
| SLH-DSA-128f | 573.0 us | 14.256 ms | 871.4 us |

In the same post, ML-DSA-65 plus ML-KEM-768 sends 5,581 bytes on the wire against 128 bytes for ECDSA-P256 plus X25519 (44x). This is one vendor's implementation, not the RustCrypto crates, on one machine.

**WASM:** `mlkem-wasm` (ML-KEM-768 via mlkem-native) is 53 KB unminified and 17 KB gzipped (GitHub README, fetched 2026-12-30).

**UNVERIFIED:** RustCrypto crate benchmarks, any WASM timings, and whether the pure-Rust crates build and run well on wasm32.

## 3. Implications for Voo

1. **Sign a digest, not the data.** One signature over a manifest or Merkle root costs a fixed few KB per dataset, not per row or chunk.
2. **Algorithm-tagged envelope.** Every key and signature carries an algorithm identifier. The pending FIPS 203 revision and HQC show the set will change.
3. **Verification is cheap; signing is rarely hot.** ML-DSA-65 verify is about 0.27 ms in the vendor run. SLH-DSA suits only long-lived archival signatures because of its size and slow signing.
4. **Keep cryptography out of the compiler and core.** Wrap reviewed libraries in an optional module to protect the footprint goals (see 13-footprint).
5. **Delegate transport.** Use the platform TLS stack (rustls) and Web Crypto where present, rather than a Voo-specific protocol.
6. **Encryption at rest:** use a KEM only to wrap a symmetric data key, so bulk encryption stays AES-GCM or ChaCha20.

## 4. Recommendation

Ship post-quantum support as an optional standard-library module, not a language feature. Defaults: **ML-DSA-65 signatures over a dataset manifest digest, inside an algorithm-tagged envelope; ML-KEM-768 for key wrapping, hybrid with X25519 on the wire.** Offer SLH-DSA as an explicit archival option.

**Main tradeoff:** the pure-Rust crates are young and unaudited (`ml-dsa` is 0.1.x), while the C-backed aws-lc-rs may be more mature, but its footprint and wasm32 cost are UNVERIFIED. Start with the RustCrypto crates behind a feature flag and make no production-grade claim until they are audited.

## 5. Open questions

- What does the FIPS 203 correction change, and does it affect interoperability?
- Do the RustCrypto crates meet Voo's size and speed targets on wasm32?
- Should signed datasets require a hybrid (classical plus PQ) signature during the transition?
- Will FN-DSA be final in time to matter for the format?
- Which Web Crypto implementations beyond Cloudflare Workers ship ML-KEM and ML-DSA?

## 6. Sources

Fetched 2026-12-30:

- https://csrc.nist.gov/pubs/fips/203/final
- https://csrc.nist.gov/pubs/fips/204/final
- https://csrc.nist.gov/pubs/fips/205/final
- https://www.nist.gov/news-events/news/2025/03/nist-selects-hqc-fifth-algorithm-post-quantum-encryption
- https://rustls.dev/docs/rustls/manual/_05_defaults/index.html
- https://crates.io/api/v1/crates/ml-kem
- https://crates.io/api/v1/crates/ml-dsa
- https://crates.io/api/v1/crates/slh-dsa
- https://raw.githubusercontent.com/RustCrypto/KEMs/master/ml-kem/README.md
- https://raw.githubusercontent.com/RustCrypto/signatures/master/ml-dsa/README.md
- https://docs.rs/slh-dsa/latest/slh_dsa/
- https://quantumsequrity.com/blog/pqc-benchmarks-2026
- https://guptadeepak.com/post-quantum-key-and-signature-sizes/
- https://developers.cloudflare.com/changelog/post/2026-09-28-webcrypto-modern-algorithms/
- https://github.com/dchest/mlkem-wasm
