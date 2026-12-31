import glob, os, statistics as st, collections, subprocess
ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
DOC = ROOT + "/docs/PHASE0.md"
d = collections.defaultdict(list)
for f in sorted(glob.glob(os.path.join(os.path.dirname(os.path.abspath(__file__)), "results", "*.csv"))):
    base = os.path.basename(f)
    for line in open(f):
        p = line.strip().split(",")
        if len(p) < 5 or p[0] == "impl": continue
        try: ms = float(p[4])
        except ValueError: continue
        lab = p[0] + ("+simd128" if base.startswith("wasmsimd") else "")
        if "threads=24" in lab: lab += "(all)"
        d[(p[1], p[3], lab)].append(ms)
M = {k: st.median(v) for k, v in d.items()}
SP = {k: 100 * (max(v) - min(v)) / st.median(v) for k, v in d.items() if len(v) == 3}
g = lambda k, p, l: M[(k, p, l)]
D1, P1, D24, P24 = "duckdb-2.0.1-threads=1", "polars-2.2.0-threads=1", "duckdb-2.0.1-threads=24(all)", "polars-2.2.0-threads=24(all)"
S = ("sort_random_u64", "-"); G1 = ("groupby_sum", "100"); G2 = ("groupby_sum", "1000000"); C = ("corr_f64", "shift=1e9")
rows = [("sort u64 random", S), ("group-by sum, 100 groups", G1), ("group-by sum, 1M groups", G2), ("corr f64, shift 1e9", C)]
best = {}
for _, kp in rows:
    cands = [l for (k, p, l) in M if (k, p) == kp and l.startswith("native-voo-")]
    best[kp] = min(cands, key=lambda l: g(*kp, l))
vb = lambda kp: g(*kp, best[kp])
r = lambda a, b: a / b
STD = "native-std-sort_unstable"; WSTD = "wasm32-std-sort_unstable"
tab = ["## Headline (median of 3 sessions, 1e7 rows, ms; lower is better)", "",
       "| Kernel | Voo native (best variant) | Voo wasm (same variant, scalar build) | DuckDB 1 thread | Polars 1 thread | DuckDB 24 threads | Polars 24 threads | std sort_unstable (native / wasm) |", "|---|---|---|---|---|---|---|---|"]
for name, kp in rows:
    b = best[kp]; w = "wasm32-" + b[len("native-"):]
    std = f"{g(*kp,STD):.1f} / {g(*kp,WSTD):.1f}" if kp == S else "-"
    tab.append(f"| {name} | {vb(kp):.1f} ({b[len('native-voo-'):]}) | {g(*kp,w):.1f} | {g(*kp,D1):.1f} | {g(*kp,P1):.1f} | {g(*kp,D24):.1f} | {g(*kp,P24):.1f} | {std} |")
pairs = []
for (k, p, l), m in sorted(M.items()):
    if l.startswith("wasm32-") and "+simd128" not in l and "(all)" not in l:
        n = M.get((k, p, "native-" + l[7:]))
        if n: pairs.append((k, p, l[7:], n, m))
ratios = [m / n for *_, n, m in pairs]
worst = [f"{k} {p} {v}" for k, p, v, n, m in pairs if m / n >= max(ratios) - 1e-9]
R11 = "native-voo-radix11-prealloc"; W11 = "wasm32-voo-radix11-prealloc"; R8 = "native-voo-radix-prealloc"
say = ["## What this says",
 f"- Sort (native): best Voo radix (11-bit, 6 passes, {g(*S,R11):.1f} ms) takes {r(g(*S,R11),g(*S,STD)):.2f}x the time of Rust `sort_unstable` ({g(*S,STD):.1f} ms), so the plan gate (ratio at most 1.0 vs ipnsort) is not met. Single-thread Polars is {g(*S,P1):.1f} ms.",
 f"- Sort (wasm): the same radix takes {g(*S,W11):.1f} ms, which is {r(g(*S,WSTD),g(*S,W11)):.2f}x faster than wasm `sort_unstable` ({g(*S,WSTD):.1f} ms). Wasm `sort_unstable` is {r(g(*S,WSTD),g(*S,STD)):.2f}x slower than native, but wasm radix is within {r(g(*S,W11),g(*S,R11)):.2f}x of native radix.",
 f"- Group-by: vs single-thread DuckDB the kernel is {r(g(*G1,D1),vb(G1)):.2f}x (100 groups) and {r(g(*G2,D1),vb(G2)):.2f}x (1M groups) faster; vs single-thread Polars {r(g(*G1,P1),vb(G1)):.2f}x and {r(g(*G2,P1),vb(G2)):.2f}x faster. Against 24-thread DuckDB it is {r(vb(G1),g(*G1,D24)):.2f}x and {r(vb(G2),g(*G2,D24)):.2f}x slower, because the kernel is single-threaded.",
 f"- Correlation: the chunked co-moment ({vb(C):.1f} ms) is {r(g(*C,'native-voo-welford'),vb(C)):.2f}x faster than Welford ({g(*C,'native-voo-welford'):.1f} ms), {r(g(*C,D1),vb(C)):.2f}x faster than single-thread DuckDB, and {r(vb(C),g(*C,P1)):.2f}x the time of single-thread Polars ({g(*C,P1):.1f} ms). Its accuracy is better than both (see below).",
 f"- Wasm vs native (same source, scalar build): wasm took {min(ratios):.2f}x to {max(ratios):.2f}x the native time across {len(pairs)} variant pairs (table below; slowest pair: {', '.join(worst)}). First measurement of the gap the plan marks UNVERIFIED.", ""]
wt = ["## Wasm vs native, per pair (median ms)", "", "| Kernel / param | Variant | Native | Wasm | Wasm / native |", "|---|---|---|---|---|"]
for k, p, v, n, m in pairs: wt.append(f"| {k} {p} | {v} | {n:.2f} | {m:.2f} | {m/n:.2f}x |")
wt.append("")
sf = ["## Sort variants (median of 3 sessions, 1e7 random u64, ms)", "", "| Variant | Native | vs native `sort_unstable` | Wasm | vs wasm `sort_unstable` |", "|---|---|---|---|---|"]
for lab, nat, was in [("std `sort_unstable`", STD, WSTD), ("Voo radix 8-bit, 8 passes, prealloc", R8, "wasm32-voo-radix-prealloc"), ("Voo radix 11-bit, 6 passes, one histogram pass, prealloc", R11, W11)]:
    sf.append(f"| {lab} | {g(*S,nat):.1f} | {r(g(*S,nat),g(*S,STD)):.2f}x | {g(*S,was):.1f} | {r(g(*S,was),g(*S,WSTD)):.2f}x |")
sf += ["", f"Native spread across sessions: 11-bit {SP[(*S,R11)]:.1f}%, 8-bit prealloc {SP[(*S,R8)]:.1f}%, so the native 11-bit vs 8-bit gap ({r(g(*S,R8),g(*S,R11)):.2f}x) is only partly above noise. Unit-tested against `sort_unstable`. Only u64 random keys were measured; the plan's sorted, few-unique and skewed distributions are untested.", ""]
unexpl = (f"- Unexplained: native radix {g(*S,'native-voo-radix'):.0f} ms vs prealloc {g(*S,R8):.0f} ms vs wasm {g(*S,'wasm32-voo-radix'):.0f} ms; "
          f"group-by 1M native {g(*G2,'native-voo-hashagg'):.0f} ms vs prealloc {g(*G2,'native-voo-hashagg-prealloc'):.0f} ms vs wasm {g(*G2,'wasm32-voo-hashagg'):.0f} ms. Cause not confirmed (suspect allocation and page-fault cost; THP is `madvise`).")
sp = sorted(SP.values()); n = len(sp)
spread = (f"Spread (max-min over median) across the 3 sessions: median {sp[(n-1)//2]:.1f}%, max {sp[-1]:.1f}%; "
          f"{sum(1 for x in sp if x <= 7)} of {n} multi-session rows are at or under 7% and {sum(1 for x in sp if x > 15)} exceed 15%. Treat differences under about 10% as noise.")
t = open(DOC).read()
def swap(a, b, new):
    global t
    i, j = t.index(a), t.index(b)
    assert i < j
    t = t[:i] + new + t[j:]
swap("## Headline", "## What this says", "\n".join(tab) + "\n\n")
swap("## What this says", "## Wasm vs native", "\n".join(say) + "\n")
swap("## Wasm vs native", "## Sort follow-up", "\n".join(wt) + "\n")
swap("## Sort follow-up", "## Correlation accuracy", "\n".join(sf) + "\n")
i = t.index("- Unexplained:"); j = t.index("\n", i); t = t[:i] + unexpl + t[j:]
i = t.index("Spread (max-min over median)"); j = t.index("Treat differences under about 10% as noise.") + len("Treat differences under about 10% as noise."); t = t[:i] + spread + t[j:]
i = t.index("and the sort gate fails"); j = t.index("\n", i)
t = t[:i] + f"and the native sort gate fails (best radix variant is {r(g(*S,R11),g(*S,STD)):.2f}x the time of `sort_unstable`; in wasm it is {r(g(*S,W11),g(*S,WSTD)):.2f}x). The correlation accuracy gate is met by the chunked kernel." + t[j:]
swap("## Environment", "## Full summary", "## Environment\n```\n" + open("results/env.txt").read() + "```\n\n")
t = t[:t.index("## Full summary")] + "## Full summary\n```\n" + subprocess.run(["python3", "-I", "summarize.py", "results"], capture_output=True, text=True).stdout + "```\n"
open(DOC, "w").write(t)
print("\n".join(tab)); print(); print("\n".join(say)); print("\n".join(sf)); print(spread)
