# 24. Security, sandboxing and licensing

Research date: 2026-12-31. Figures come from pages fetched on that date. Searches were not available, so coverage is limited to fetched primary sources.

## 1. Key findings

- **Wasm is a capability sandbox by construction.** Wasmtime's docs say the call stack is inaccessible, memory accesses are bounds-checked, control transfers go to type-checked targets, and all I/O goes through explicit imports. Wasmtime adds defence in depth: a 2GB guard region and zeroing of reused memory.
- **WASI filesystem access is capability-based:** applications can only reach files and directories they were given.
- **WASI 0.3 shipped on 2026-06-11** with native async. Wasmtime 46+ enables it by default, and 0.3.x patch releases follow a two-month train.
- **Process-level permission models are weaker.** Deno is default-deny, but all code on one thread shares one privilege level, and the initial static import graph loads without permission checks. Deno's own docs recommend a VM or microVM for truly untrusted code. Node's permission model is stable but described as a "seat belt" that gives no guarantees against malicious code, and symlinks are followed outside granted paths.
- **Supply-chain attacks are routine.** xz (CVE-2024-3094) hid a backdoor in release tarballs. The npm "Shai-Hulud" worm compromised over 500 packages. Mitigations in use are shared audits (cargo-vet), signed build provenance (SLSA Build L1 to L3) and reproducible builds.
- **Licences used by comparable projects:** Rust is dual MIT/Apache-2.0, LLVM is Apache-2.0 with LLVM exceptions, Go is BSD-style, Zig is MIT, and Swift is Apache-2.0 (its text mentions a runtime library exception).

## 2. Numbers

| Item | Value | Source, date |
|---|---|---|
| Latest Wasmtime | v52.0.1 | GitHub API, published 2026-12-22 |
| Latest Rust | 1.101.0 | GitHub API, published 2026-12-24 |
| Latest Deno | v2.9.10 | GitHub API, published 2026-12-22 |
| Latest cargo-vet | v0.10.5 | GitHub API, published 2026-12-11 |
| Debian reproducible, unstable/amd64 | 40336 of 42396 source packages (95.1%) (re-verified 2026-12-31) | tests.reproducible-builds.org, page undated, fetched 2026-12-31 |
| Debian reproducible, forky/amd64 | 39237 of 40753 (96.3%) | same |
| xz backdoor severity | CVSS v3.1 10.0 | NVD API, record published 2024-03-29 |
| npm worm scale | over 500 packages | CISA alert, 2025-09-23 |
| EU CRA | in force 2024-12-10; reporting duties from 2026-09-11; main obligations from 2027-12-11 | EC CRA page, updated 2026-11-23 |
| Wasmtime guard region | 2GB | Wasmtime security docs, undated |
| Cost of capability checks | UNVERIFIED | not measured |
| Count of Wasmtime sandbox-escape CVEs | UNVERIFIED | not fetched |

Note: BRIEF.md lists wasmtime 47 and rustc 1.94.1, which are behind the versions above.

## 3. Implications for Voo

1. **No ambient authority.** Standard-library I/O takes explicit handle arguments, and `main` receives a capability set. This maps one-to-one onto WASI imports.
2. **Privilege per package, not per thread.** Deno's shared-thread privilege is a known limit. Voo packages should declare the capabilities they need in the manifest, and the compiler should check that declaration.
3. **Untrusted code runs only on the Wasm backend.** The native backend has no sandbox and should be documented as trusted-code only. This matters for AI-agent tools and plugins.
4. **Compile-time code is attack surface.** Build scripts and macros should not run with network or filesystem access by default.
5. **Supply chain.** Use a hash-pinned lockfile and cargo-vet-style audit records. Vet the compiler's own Rust dependencies the same way.
6. **Reproducible builds as a design constraint.** Compiler output should be deterministic, with no embedded timestamps or absolute paths. Pin the toolchain version.

## 4. Recommendation

License the compiler, runtime and standard library under **Apache-2.0 WITH LLVM-exception**.

- The LLVM text allows embedded portions to be redistributed in object form without the Apache conditions. SPDX says the exception was created for use with Apache-2.0.
- This fits Voo because compiled programs embed runtime code.
- Apache-2.0 is also what the Wasmtime LICENSE file contains, which lowers friction with the Wasm ecosystem.
- The main tradeoff is that a permissive licence gives no copyleft protection. Anyone can build a proprietary fork or hosted service without contributing back.

## 5. Open questions

- How are open-source projects treated under the CRA? The EC page only says there is a "special approach", and I did not fetch the details. UNVERIFIED.
- What are Sigstore's current signing and verification workflows? The docs page timed out. UNVERIFIED.
- Is SLSA v1.2 materially different from v1.0? The v1.2 URL I guessed returned 404, so the level descriptions here come from the v1.0 page, which is marked retired and points to v1.2 as current.
- Does the Wasmtime LICENSE file include the LLVM exception? The fetched excerpt only showed the Apache-2.0 text. UNVERIFIED.
- Does Apache-2.0's patent grant suit the owner's goals? Not re-verified in this run, and this is a legal question.
- What does a capability check cost on hot data-processing paths? It needs benchmarking.

## 6. Sources

Fetched successfully (HTTP 200):

- https://api.github.com/repos/bytecodealliance/wasmtime/releases/latest
- https://api.github.com/repos/rust-lang/rust/releases/latest
- https://api.github.com/repos/denoland/deno/releases/latest
- https://api.github.com/repos/mozilla/cargo-vet/releases/latest
- https://docs.wasmtime.dev/security.html
- https://raw.githubusercontent.com/bytecodealliance/wasmtime/main/LICENSE
- https://docs.deno.com/runtime/fundamentals/security/
- https://nodejs.org/api/permissions.html
- https://wasi.dev/roadmap
- https://wasi.dev/
- https://component-model.bytecodealliance.org/design/why-component-model.html
- https://reproducible-builds.org/
- https://reproducible-builds.org/docs/definition/
- https://tests.reproducible-builds.org/debian/reproducible.html
- https://slsa.dev/spec/v1.0/levels
- https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2024-3094
- https://mozilla.github.io/cargo-vet/
- https://www.cisa.gov/news-events/alerts/2025/09/23/widespread-supply-chain-compromise-impacting-npm-ecosystem
- https://blog.rust-lang.org/2025/09/12/crates-io-phishing-campaign/
- https://digital-strategy.ec.europa.eu/en/policies/cyber-resilience-act
- https://www.rust-lang.org/policies/licenses
- https://spdx.org/licenses/LLVM-exception.html
- https://raw.githubusercontent.com/llvm/llvm-project/main/llvm/LICENSE.TXT
- https://raw.githubusercontent.com/swiftlang/swift/main/LICENSE.txt
- https://raw.githubusercontent.com/golang/go/master/LICENSE
- https://raw.githubusercontent.com/ziglang/zig/master/LICENSE

Attempted but not used: docs.sigstore.dev (timeout), slsa.dev v1.2 levels (404), a crates.io malicious-crates blog URL (404).
