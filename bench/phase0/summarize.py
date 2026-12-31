import glob, os, statistics as st, collections, sys
d = collections.defaultdict(list)
for f in sorted(glob.glob(sys.argv[1] + "/*.csv")):
    base = os.path.basename(f)
    for line in open(f):
        p = line.strip().split(",")
        if len(p) < 5 or p[0] == "impl":
            continue
        try:
            ms = float(p[4])
        except ValueError:
            continue
        label = p[0]
        if base.startswith("wasmsimd"):
            label += "+simd128"
        if "threads=24" in label:
            label += "(all)"
        d[(p[1], p[3], label)].append(ms)
kern = collections.defaultdict(dict)
for (k, param, impl), v in d.items():
    kern[(k, param)][impl] = v
print("kernel          param   impl                                     median     min     max  spread%  n")
for key in sorted(kern):
    for impl, v in sorted(kern[key].items(), key=lambda kv: st.median(kv[1])):
        m = st.median(v)
        print(f"{key[0]:15s} {key[1]:7s} {impl:40s} {m:8.2f} {min(v):7.2f} {max(v):7.2f} {100*(max(v)-min(v))/m:7.1f}  {len(v)}")
    print()
