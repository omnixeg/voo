import copy, json, os, re, subprocess, sys
BIN = sys.argv[1]
HERE = os.path.dirname(os.path.abspath(__file__))
SCHEMA = json.load(open(os.path.join(HERE, "..", "agent", "check-output.schema.json")))
KNOWN = {"$schema", "title", "description", "type", "const", "enum", "required", "properties", "additionalProperties",
         "items", "minimum", "pattern", "oneOf", "$ref", "$defs"}

def types_ok(v, t):
    if t == "object": return isinstance(v, dict)
    if t == "array": return isinstance(v, list)
    if t == "string": return isinstance(v, str)
    if t == "integer": return isinstance(v, int) and not isinstance(v, bool)
    if t == "boolean": return isinstance(v, bool)
    if t == "null": return v is None
    raise ValueError("unsupported type " + t)

def validate(v, s, path="$"):
    unknown = set(s) - KNOWN
    if unknown:
        raise ValueError(f"validator does not support keywords {sorted(unknown)} at {path}")
    if "$ref" in s:
        node = SCHEMA
        for part in s["$ref"].lstrip("#/").split("/"):
            node = node[part]
        return validate(v, node, path)
    errs = []
    if "oneOf" in s:
        hits = [validate(v, sub, path) for sub in s["oneOf"]]
        if sum(1 for h in hits if not h) != 1:
            return [f"{path}: does not match exactly one alternative"]
        return []
    if "type" in s and not types_ok(v, s["type"]):
        return [f"{path}: expected {s['type']}, got {type(v).__name__}"]
    if "const" in s and v != s["const"]: errs.append(f"{path}: not {s['const']!r}")
    if "enum" in s and v not in s["enum"]: errs.append(f"{path}: {v!r} not in {s['enum']}")
    if "minimum" in s and isinstance(v, int) and v < s["minimum"]: errs.append(f"{path}: below {s['minimum']}")
    if "pattern" in s and isinstance(v, str) and not re.search(s["pattern"], v): errs.append(f"{path}: {v!r} does not match {s['pattern']}")
    if isinstance(v, dict):
        for k in s.get("required", []):
            if k not in v: errs.append(f"{path}: missing {k}")
        props = s.get("properties", {})
        if s.get("additionalProperties") is False:
            for k in v:
                if k not in props: errs.append(f"{path}: unexpected key {k}")
        for k, sub in props.items():
            if k in v: errs += validate(v[k], sub, f"{path}.{k}")
    if isinstance(v, list) and "items" in s:
        for i, x in enumerate(v): errs += validate(x, s["items"], f"{path}[{i}]")
    return errs

bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)

def run(args, stdin=None):
    r = subprocess.run([BIN, "check", "--json"] + args, capture_output=True, text=True, input=stdin)
    return r.returncode, r.stdout

files = []
for sub in ("valid", "invalid"):
    for f in sorted(os.listdir(os.path.join(HERE, sub))):
        if f.endswith(".voo"): files.append((sub, os.path.join(HERE, sub, f)))
seen_fix = seen_null_fix = 0
for sub, p in files:
    rc, out = run([p])
    j = json.loads(out.strip().splitlines()[0])
    errs = validate(j, SCHEMA)
    consistent = (j["ok"] == (len(j["diagnostics"]) == 0)) and j["error_count"] == len(j["diagnostics"]) and (rc == 0) == j["ok"]
    check(not errs and consistent, f"{sub}/{os.path.basename(p)} matches the schema, ok/error_count/exit code agree", "; ".join(errs[:2]))
    for d in j["diagnostics"]:
        seen_fix += d["fix"] is not None
        seen_null_fix += d["fix"] is None
rc, out = run(["-"], stdin='table t(a: i64) from "t.csv";\nt |> filter(a = 1);\n')
j = json.loads(out.strip().splitlines()[0])
check(not validate(j, SCHEMA) and j["file"] == "-" and rc == 1, "standard input output matches the schema, file is - and the exit code is 1")
check(seen_fix > 0 and seen_null_fix > 0, f"the run covered diagnostics with a fix ({seen_fix}) and without ({seen_null_fix})")

base = json.loads(run([os.path.join(HERE, "invalid", "i40_single_equals_filter.voo")])[1].strip().splitlines()[0])
def corrupt(label, fn):
    j = copy.deepcopy(base)
    fn(j)
    check(bool(validate(j, SCHEMA)), f"validator rejects: {label}")
corrupt("an unknown top-level key", lambda j: j.update(extra=1))
corrupt("ok as a string", lambda j: j.update(ok="yes"))
corrupt("a missing error_count", lambda j: j.pop("error_count"))
corrupt("version 2", lambda j: j.update(version=2))
corrupt("a lowercase code", lambda j: j["diagnostics"][0].update(code="e0100"))
corrupt("severity warning", lambda j: j["diagnostics"][0].update(severity="warning"))
corrupt("a fix without applicability", lambda j: j["diagnostics"][0]["fix"].pop("applicability"))
corrupt("an unknown applicability", lambda j: j["diagnostics"][0]["fix"].update(applicability="Sure"))
corrupt("a negative span start", lambda j: j["diagnostics"][0]["span"].update(start=-1))
corrupt("a span field as a string", lambda j: j["diagnostics"][0]["span"].update(line="2"))
corrupt("notes as a string", lambda j: j["diagnostics"][0].update(notes="x"))
corrupt("an unknown key inside a fix span", lambda j: j["diagnostics"][0]["fix"]["span"].update(extra=0))
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
