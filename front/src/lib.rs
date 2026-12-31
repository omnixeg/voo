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
