# Verification report (2026-12-31)

- Reports: 24/24, all with the required 6 sections: yes
- Unique source URLs: 380; HTTP 2xx/3xx: 374; failing: 6 (listed in url-status.tsv)
- PLAN.md words: 1784 (cap 1800)
- Limits: a URL returning 200 shows the page exists, not that it supports the claim. UNVERIFIED markers (103) still need manual or benchmark confirmation.

## Claim-level check (24 workers, 5 claims each)
- 120 claims checked against fetched sources: 114 confirmed, 5 contradicted, 1 not found.
- Corrected in the reports (originals kept in docs/verify/original/): 02 scan and write throughput (live page drifted slightly), 06 simdjson vs Serde (5.52 vs 1.90 GB/s), 19 ClickBench failed-query penalty (300 s then doubled = 600 s), 24 Debian reproducible count (40336).
- Not found: 09 wasmtime v52.0.1. The GitHub API returned 403 (rate limit); the releases atom feed lists v52.0.1 on 2026-12-22, so the claim stands.
- PLAN.md contained none of the corrected figures, so it was not changed.
- Per-report evidence: docs/verify/claims/NN.md. Limits: 5 claims per report is a sample, not an audit of every figure; vendor benchmark numbers remain vendor claims.
