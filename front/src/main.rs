use std::io::Read;
use std::path::Path;
use voo_front::{analyze, diag};

fn usage() -> ! {
    eprintln!("usage: voo check [--json] [--fix] <file|->\n       voo plan <file|->\n       voo run <file|->");
    std::process::exit(2);
}

fn main() {
    let mut json = false;
    let mut fix = false;
    let mut cmd: Option<String> = None;
    let mut file: Option<String> = None;
    for a in std::env::args().skip(1) {
        match a.as_str() {
            "--json" => json = true,
            "--fix" => fix = true,
            "check" | "plan" | "run" if cmd.is_none() => cmd = Some(a),
            _ => file = Some(a),
        }
    }
    let (cmd, file) = match (cmd, file) {
        (Some(c), Some(f)) => (c, f),
        _ => usage(),
    };
    let mut src = String::new();
    let res = if file == "-" { std::io::stdin().read_to_string(&mut src).map(|_| ()) } else { std::fs::read_to_string(&file).map(|s| src = s) };
    if let Err(e) = res {
        eprintln!("cannot read {}: {}", file, e);
        std::process::exit(2);
    }
    let out = analyze(&src);
    if cmd == "check" {
        if fix {
            print!("{}", diag::apply_fixes(&src, &out.diags));
            return;
        }
        if json {
            println!("{}", diag::to_json(&file, &src, &out.diags));
        } else if out.diags.is_empty() {
            println!("ok");
        } else {
            eprint!("{}", diag::render_human(&file, &src, &out.diags));
        }
        std::process::exit(if out.diags.is_empty() { 0 } else { 1 });
    }
    if !out.diags.is_empty() {
        eprint!("{}", diag::render_human(&file, &src, &out.diags));
        std::process::exit(1);
    }
    if cmd == "run" {
        let base = Path::new(&file).parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        for (i, p) in out.plans.iter().enumerate() {
            match voo_front::exec::run(p, base) {
                Ok(t) => {
                    if i > 0 {
                        println!();
                    }
                    print!("{}", voo_front::exec::to_csv(&t));
                }
                Err(e) => {
                    eprintln!("runtime error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        return;
    }
    let texts: Vec<String> = out.plans.iter().map(|p| p.explain()).collect();
    print!("{}", texts.join("\n"));
}

#[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
#[global_allocator]
static GLOBAL: voo_front::hugealloc::HugeAlloc = voo_front::hugealloc::HugeAlloc;
