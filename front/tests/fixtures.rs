use std::fs;
use std::path::PathBuf;
use voo_front::{analyze, diag};

fn files(dir: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(format!("{}/tests/{}", env!("CARGO_MANIFEST_DIR"), dir))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "voo"))
        .collect();
    v.sort();
    v
}

#[test]
fn fixture_counts() {
    assert!(files("valid").len() >= 12);
    assert!(files("invalid").len() >= 25);
}

#[test]
fn valid_fixtures_have_no_diagnostics() {
    let mut bad = vec![];
    for p in files("valid") {
        let src = fs::read_to_string(&p).unwrap();
        let o = analyze(&src);
        if !o.diags.is_empty() {
            bad.push(format!("{}:\n{}", p.display(), diag::render_human("f", &src, &o.diags)));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn invalid_fixtures_report_exactly_the_expected_codes() {
    let mut bad = vec![];
    for p in files("invalid") {
        let src = fs::read_to_string(&p).unwrap();
        let first = src.lines().next().unwrap_or("");
        let mut want: Vec<String> = first.strip_prefix("# expect:").expect("missing expect header").split_whitespace().map(String::from).collect();
        want.sort();
        let o = analyze(&src);
        let mut got: Vec<String> = o.diags.iter().map(|d| d.code.to_string()).collect();
        got.sort();
        if want != got {
            bad.push(format!("{}: expected {:?}, got {:?}", p.file_name().unwrap().to_string_lossy(), want, got));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn machine_applicable_fixes_repair_the_source() {
    for src in ["table t(a: i64) from \"t.csv\";\nt | limit(1);\n", "table t(a: i64) from \"t.csv\"\nt |> limit(1);\n"] {
        let o = analyze(src);
        assert!(!o.diags.is_empty());
        let fixed = diag::apply_fixes(src, &o.diags);
        let again = analyze(&fixed);
        assert!(again.diags.is_empty(), "fixed source still fails: {}\n{}", fixed, diag::render_human("f", &fixed, &again.diags));
    }
}

#[test]
fn plan_explain_lists_operators_top_down() {
    let o = analyze("table orders(id: u64, amount: f64) from \"o.csv\";\norders |> filter(amount > 1.0) |> sort(amount, desc: true) |> limit(5);\n");
    assert!(o.diags.is_empty());
    assert_eq!(o.plans.len(), 1);
    let e = o.plans[0].explain();
    let (a, b, c, d) = (e.find("Limit 5"), e.find("Sort"), e.find("Filter"), e.find("Scan orders"));
    assert!(a.is_some() && a < b && b < c && c < d, "{}", e);
    assert!(e.contains("amount desc"));
}

#[test]
fn json_output_is_single_line_and_has_version() {
    let src = "orders |> limit(1);\n";
    let o = analyze(src);
    let j = diag::to_json("f.voo", src, &o.diags);
    assert!(!j.contains('\n'));
    assert!(j.starts_with("{\"version\":1,"));
    assert!(j.contains("\"code\":\"E0200\""));
}

#[test]
fn human_caret_lines_up_with_the_source_column() {
    let src = "table t(a: i64) from \"t.csv\";\nt |> filter(b > 1);\n";
    let o = analyze(src);
    let r = diag::render_human("f", src, &o.diags);
    let lines: Vec<&str> = r.lines().collect();
    let i = lines.iter().position(|l| l.contains("t |> filter(b > 1);")).unwrap();
    let src_col = lines[i].find('b').unwrap();
    let caret_col = lines[i + 1].find('^').unwrap();
    assert_eq!(src_col, caret_col, "\n{}", r);
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

#[test]
fn mutated_inputs_never_panic_and_always_terminate() {
    let seeds: Vec<String> = files("valid").iter().chain(files("invalid").iter()).map(|p| fs::read_to_string(p).unwrap()).collect();
    let junk = ["|", "|>", "(", ")", ";", "\"", ",", ":", "=", "!", "@", "\u{e9}", "\u{1F600}", "let ", "table ", "from ", "999999999999999999999", "1.", ".5", "#", "\n", "\\"];
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut runs = 0;
    for _ in 0..100 {
        for seed in &seeds {
            let mut s = seed.clone();
            for _ in 0..1 + rng.below(4) {
                let chars: Vec<(usize, char)> = s.char_indices().collect();
                let at = if chars.is_empty() { 0 } else { chars[rng.below(chars.len())].0 };
                match rng.below(3) {
                    0 if !s.is_empty() => {
                        let ch = s[at..].chars().next().map_or(0, |c| c.len_utf8());
                        s.replace_range(at..at + ch, "");
                    }
                    1 => s.insert_str(at, junk[rng.below(junk.len())]),
                    _ => s.truncate(at),
                }
            }
            let o = analyze(&s);
            let _ = diag::to_json("f", &s, &o.diags);
            let _ = diag::render_human("f", &s, &o.diags);
            let fixed = diag::apply_fixes(&s, &o.diags);
            let _ = analyze(&fixed);
            for p in &o.plans {
                let _ = p.explain();
            }
            runs += 1;
        }
    }
    assert!(runs >= 4000, "runs={}", runs);
}
