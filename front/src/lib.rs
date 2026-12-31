pub mod ast;
pub mod check;
pub mod diag;
pub mod exec;
pub mod ffi;
pub mod lexer;
pub mod parser;
pub mod plan;

pub struct Output {
    pub diags: Vec<diag::Diag>,
    pub plans: Vec<plan::Plan>,
}

// Runs a program whose tables are read from `files` (path as written in the program -> file text) instead of the disk.
// Returns the result tables as CSV text, separated by a blank line, like `voo run`.
pub fn run_in_memory(source: &str, files: &std::collections::HashMap<String, String>) -> Result<String, String> {
    let o = analyze(source);
    if !o.diags.is_empty() {
        return Err(diag::render_human("program", source, &o.diags));
    }
    let _guard = exec::use_memory_files(std::rc::Rc::new(files.clone()));
    let mut out = String::new();
    for (i, p) in o.plans.iter().enumerate() {
        let t = exec::run(p, std::path::Path::new("")).map_err(|e| format!("runtime error: {}", e))?;
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&exec::to_csv(&t));
    }
    Ok(out)
}

pub fn analyze(src: &str) -> Output {
    let (toks, mut diags) = lexer::lex(src);
    let (prog, pd) = parser::parse(src, toks);
    diags.extend(pd);
    let (plans, cd) = check::check(&prog);
    diags.extend(cd);
    diags.sort_by_key(|d| d.span.start);
    Output { diags, plans }
}

#[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
pub mod hugealloc;
