wit_bindgen::generate!({ world: "engine", path: "wit" });

use exports::voo::engine::query::{Diagnostic, File, Guest};

struct Engine;

impl Guest for Engine {
    fn check(source: String) -> Vec<Diagnostic> {
        voo_front::analyze(&source)
            .diags
            .iter()
            .map(|d| Diagnostic { code: d.code.to_string(), message: d.message.clone(), start: d.span.start as u32, end: d.span.end as u32 })
            .collect()
    }

    fn run_files(source: String, files: Vec<File>) -> Result<String, String> {
        let map: std::collections::HashMap<String, String> = files.into_iter().map(|f| (f.path, f.text)).collect();
        voo_front::run_in_memory(&source, &map)
    }

    fn run(source: String, base_dir: String) -> Result<String, String> {
        let o = voo_front::analyze(&source);
        if !o.diags.is_empty() {
            return Err(voo_front::diag::render_human("program", &source, &o.diags));
        }
        let base = std::path::Path::new(&base_dir);
        let mut out = String::new();
        for (i, p) in o.plans.iter().enumerate() {
            let t = voo_front::exec::run(p, base).map_err(|e| format!("runtime error: {}", e))?;
            if i > 0 {
                out.push('\n');
            }
            out.push_str(&voo_front::exec::to_csv(&t));
        }
        Ok(out)
    }
}

export!(Engine);
