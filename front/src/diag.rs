#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Span {
        Span { start, end }
    }
    pub fn to(self, other: Span) -> Span {
        Span { start: self.start, end: other.end.max(self.start) }
    }
}

#[derive(Clone, Debug)]
pub struct Fix {
    pub span: Span,
    pub replacement: String,
    pub applicability: &'static str,
}

#[derive(Clone, Debug)]
pub struct Diag {
    pub code: &'static str,
    pub message: String,
    pub span: Span,
    pub notes: Vec<String>,
    pub fix: Option<Fix>,
}

impl Diag {
    pub fn new(code: &'static str, message: impl Into<String>, span: Span) -> Diag {
        Diag { code, message: message.into(), span, notes: vec![], fix: None }
    }
    pub fn note(mut self, n: impl Into<String>) -> Diag {
        self.notes.push(n.into());
        self
    }
    pub fn fix(mut self, span: Span, replacement: impl Into<String>, applicability: &'static str) -> Diag {
        self.fix = Some(Fix { span, replacement: replacement.into(), applicability });
        self
    }
}

pub fn line_col(src: &str, off: usize) -> (usize, usize) {
    let off = off.min(src.len());
    let (mut line, mut col) = (1, 1);
    for (i, ch) in src.char_indices() {
        if i >= off {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

pub fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn span_json(src: &str, s: Span) -> String {
    let (l, c) = line_col(src, s.start);
    let (el, ec) = line_col(src, s.end);
    format!("{{\"start\":{},\"end\":{},\"line\":{},\"col\":{},\"end_line\":{},\"end_col\":{}}}", s.start, s.end, l, c, el, ec)
}

pub fn to_json(file: &str, src: &str, diags: &[Diag]) -> String {
    let items: Vec<String> = diags
        .iter()
        .map(|d| {
            let notes = d.notes.iter().map(|n| json_str(n)).collect::<Vec<_>>().join(",");
            let fix = match &d.fix {
                Some(f) => format!(
                    "{{\"replacement\":{},\"span\":{},\"applicability\":{}}}",
                    json_str(&f.replacement),
                    span_json(src, f.span),
                    json_str(f.applicability)
                ),
                None => "null".to_string(),
            };
            format!(
                "{{\"code\":{},\"severity\":\"error\",\"message\":{},\"span\":{},\"notes\":[{}],\"fix\":{}}}",
                json_str(d.code),
                json_str(&d.message),
                span_json(src, d.span),
                notes,
                fix
            )
        })
        .collect();
    format!(
        "{{\"version\":1,\"file\":{},\"ok\":{},\"error_count\":{},\"diagnostics\":[{}]}}",
        json_str(file),
        diags.is_empty(),
        diags.len(),
        items.join(",")
    )
}

pub fn render_human(file: &str, src: &str, diags: &[Diag]) -> String {
    let mut o = String::new();
    for d in diags {
        let (l, c) = line_col(src, d.span.start);
        let text = src.lines().nth(l - 1).unwrap_or("");
        let a = d.span.start.min(src.len());
        let b = d.span.end.min(src.len()).max(a);
        let width = src.get(a..b).unwrap_or("").chars().take_while(|c| *c != '\n').count().max(1);
        o.push_str(&format!("error[{}]: {}\n --> {}:{}:{}\n    |\n{:>3} | {}\n    | {}{}\n", d.code, d.message, file, l, c, l, text, " ".repeat(c - 1), "^".repeat(width)));
        for n in &d.notes {
            o.push_str(&format!("  = note: {}\n", n));
        }
        if let Some(f) = &d.fix {
            o.push_str(&format!("  = help ({}): replace with `{}`\n", f.applicability, f.replacement));
        }
        o.push('\n');
    }
    o
}

pub fn apply_fixes(src: &str, diags: &[Diag]) -> String {
    let mut fixes: Vec<&Fix> = diags.iter().filter_map(|d| d.fix.as_ref()).filter(|f| f.applicability == "MachineApplicable").collect();
    fixes.sort_by_key(|a| std::cmp::Reverse(a.span.start));
    let mut out = src.to_string();
    let mut limit = usize::MAX;
    for f in fixes {
        if f.span.end > limit || f.span.end > out.len() {
            continue;
        }
        out.replace_range(f.span.start..f.span.end, &f.replacement);
        limit = f.span.start;
    }
    out
}
