import sys
import numpy as np, pandas as pd
out = sys.argv[1] if len(sys.argv) > 1 else "t.csv"
rng = np.random.default_rng(5)
N = 1_000_000
mixed = np.array([f"key{i:05d}" for i in range(1000)] + [f"longer-key-with-more-text-{i:07d}" for i in range(100_000)])
pd.DataFrame({"s": mixed[rng.integers(0, len(mixed), N)], "g": rng.integers(0, 1000, N), "k": rng.integers(0, 1_000_000, N)}).to_csv(out, index=False)
print("wrote", out)
