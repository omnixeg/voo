use crate::diag::{Diag, Span};

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(String),
    Int(i64),
    Float(f64),
    Str(String),
    Pipe,
    LParen,
    RParen,
    Comma,
    Colon,
    Semi,
    Assign,
    Plus,
    Minus,
    Star,
    Slash,
    Lt,
    Le,
    Gt,
    Ge,
    EqEq,
    Ne,
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
}

fn tk(tok: Tok, s: usize, e: usize) -> Token {
    Token { tok, span: Span::new(s, e) }
}

pub fn lex(src: &str) -> (Vec<Token>, Vec<Diag>) {
    let b = src.as_bytes();
    let n = b.len();
    let mut i = 0;
    let mut toks: Vec<Token> = vec![];
    let mut diags: Vec<Diag> = vec![];
    while i < n {
        let c = b[i];
        match c {
            b' ' | b'\t' | b'\r' | b'\n' => i += 1,
            b'#' => {
                while i < n && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let s = i;
                while i < n && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                toks.push(tk(Tok::Ident(src[s..i].to_string()), s, i));
            }
            b'0'..=b'9' => {
                let s = i;
                while i < n && b[i].is_ascii_digit() {
                    i += 1;
                }
                let mut float = false;
                if i + 1 < n && b[i] == b'.' && b[i + 1].is_ascii_digit() {
                    float = true;
                    i += 1;
                    while i < n && b[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                let text = &src[s..i];
                if float {
                    toks.push(tk(Tok::Float(text.parse().unwrap()), s, i));
                } else {
                    match text.parse::<i64>() {
                        Ok(v) => toks.push(tk(Tok::Int(v), s, i)),
                        Err(_) => {
                            diags.push(Diag::new("E0003", "integer literal is too large", Span::new(s, i)).note("integers must fit in 64 bits (i64)"));
                            toks.push(tk(Tok::Int(0), s, i));
                        }
                    }
                }
            }
            b'"' => {
                let s = i;
                i += 1;
                let mut val = String::new();
                let mut closed = false;
                while i < n {
                    let ch = src[i..].chars().next().unwrap();
                    if ch == '\n' {
                        break;
                    }
                    i += ch.len_utf8();
                    if ch == '"' {
                        closed = true;
                        break;
                    }
                    if ch == '\\' && i < n {
                        let e = src[i..].chars().next().unwrap();
                        if e != '\n' {
                            i += e.len_utf8();
                            match e {
                                'n' => val.push('\n'),
                                't' => val.push('\t'),
                                other => val.push(other),
                            }
                            continue;
                        }
                    }
                    val.push(ch);
                }
                if !closed {
                    diags.push(Diag::new("E0002", "unterminated string literal", Span::new(s, i)).note("a string must be closed with a double quote on the same line"));
                }
                toks.push(tk(Tok::Str(val), s, i));
            }
            b'|' => {
                if i + 1 < n && b[i + 1] == b'>' {
                    toks.push(tk(Tok::Pipe, i, i + 2));
                    i += 2;
                } else if i + 1 < n && b[i + 1] == b'|' {
                    diags.push(Diag::new("E0001", "unexpected `||`", Span::new(i, i + 2)).note("conditions are combined with `or`, not `||`").fix(Span::new(i, i + 2), "or", "MaybeIncorrect"));
                    toks.push(tk(Tok::Ident("or".to_string()), i, i + 2));
                    i += 2;
                } else {
                    diags.push(Diag::new("E0001", "unexpected `|`", Span::new(i, i + 1)).note("the pipe operator is `|>`").fix(Span::new(i, i + 1), "|>", "MachineApplicable"));
                    toks.push(tk(Tok::Pipe, i, i + 1));
                    i += 1;
                }
            }
            b'(' => { toks.push(tk(Tok::LParen, i, i + 1)); i += 1; }
            b')' => { toks.push(tk(Tok::RParen, i, i + 1)); i += 1; }
            b',' => { toks.push(tk(Tok::Comma, i, i + 1)); i += 1; }
            b':' => { toks.push(tk(Tok::Colon, i, i + 1)); i += 1; }
            b';' => { toks.push(tk(Tok::Semi, i, i + 1)); i += 1; }
            b'+' => { toks.push(tk(Tok::Plus, i, i + 1)); i += 1; }
            b'-' => { toks.push(tk(Tok::Minus, i, i + 1)); i += 1; }
            b'*' => { toks.push(tk(Tok::Star, i, i + 1)); i += 1; }
            b'/' => { toks.push(tk(Tok::Slash, i, i + 1)); i += 1; }
            b'<' => {
                if i + 1 < n && b[i + 1] == b'=' { toks.push(tk(Tok::Le, i, i + 2)); i += 2; } else { toks.push(tk(Tok::Lt, i, i + 1)); i += 1; }
            }
            b'>' => {
                if i + 1 < n && b[i + 1] == b'=' { toks.push(tk(Tok::Ge, i, i + 2)); i += 2; } else { toks.push(tk(Tok::Gt, i, i + 1)); i += 1; }
            }
            b'=' => {
                if i + 1 < n && b[i + 1] == b'=' { toks.push(tk(Tok::EqEq, i, i + 2)); i += 2; } else { toks.push(tk(Tok::Assign, i, i + 1)); i += 1; }
            }
            b'&' => {
                if i + 1 < n && b[i + 1] == b'&' {
                    diags.push(Diag::new("E0001", "unexpected `&&`", Span::new(i, i + 2)).note("conditions are combined with `and`, not `&&`").fix(Span::new(i, i + 2), "and", "MaybeIncorrect"));
                    toks.push(tk(Tok::Ident("and".to_string()), i, i + 2));
                    i += 2;
                } else {
                    diags.push(Diag::new("E0001", "unexpected `&`", Span::new(i, i + 1)).note("conditions are combined with `and`, not `&`"));
                    i += 1;
                }
            }
            b'!' => {
                if i + 1 < n && b[i + 1] == b'=' {
                    toks.push(tk(Tok::Ne, i, i + 2));
                    i += 2;
                } else {
                    diags.push(Diag::new("E0001", "unexpected `!`", Span::new(i, i + 1)).note("use `not` for boolean negation and `!=` for inequality"));
                    i += 1;
                }
            }
            _ => {
                let ch = src[i..].chars().next().unwrap();
                let len = ch.len_utf8();
                diags.push(Diag::new("E0001", format!("unexpected character `{}`", ch), Span::new(i, i + len)));
                i += len;
            }
        }
    }
    toks.push(tk(Tok::Eof, n, n));
    (toks, diags)
}
