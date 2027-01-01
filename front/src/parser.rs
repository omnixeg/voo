use crate::ast::*;
use crate::diag::*;
use crate::lexer::{Tok, Token};

type R<T> = Result<T, ()>;
const RESERVED: &[&str] = &["let", "table", "from", "and", "or", "not"];

pub fn describe(t: &Tok) -> String {
    match t {
        Tok::Ident(s) => format!("`{}`", s),
        Tok::Int(v) => format!("`{}`", v),
        Tok::Float(v) => format!("`{:?}`", v),
        Tok::Str(_) => "a string".into(),
        Tok::Pipe => "`|>`".into(),
        Tok::LParen => "`(`".into(),
        Tok::RParen => "`)`".into(),
        Tok::Comma => "`,`".into(),
        Tok::Colon => "`:`".into(),
        Tok::Semi => "`;`".into(),
        Tok::Assign => "`=`".into(),
        Tok::Plus => "`+`".into(),
        Tok::Minus => "`-`".into(),
        Tok::Star => "`*`".into(),
        Tok::Slash => "`/`".into(),
        Tok::Lt => "`<`".into(),
        Tok::Le => "`<=`".into(),
        Tok::Gt => "`>`".into(),
        Tok::Ge => "`>=`".into(),
        Tok::EqEq => "`==`".into(),
        Tok::Ne => "`!=`".into(),
        Tok::Eof => "end of input".into(),
    }
}

struct Parser<'a> {
    src: &'a str,
    toks: Vec<Token>,
    pos: usize,
    diags: Vec<Diag>,
}

fn mk_bin(op: &'static str, l: Expr, r: Expr) -> Expr {
    let span = l.span.to(r.span);
    Expr { kind: ExprKind::Bin { op, l: Box::new(l), r: Box::new(r) }, span }
}

impl<'a> Parser<'a> {
    fn peek(&self) -> &Token {
        &self.toks[self.pos]
    }
    fn bump(&mut self) -> Token {
        let t = self.toks[self.pos].clone();
        if self.pos < self.toks.len() - 1 {
            self.pos += 1;
        }
        t
    }
    fn kw(&self, w: &str) -> bool {
        matches!(&self.peek().tok, Tok::Ident(s) if s == w)
    }
    fn fail<T>(&mut self, msg: String, span: Span) -> R<T> {
        self.diags.push(Diag::new("E0100", msg, span));
        Err(())
    }
    // Closing `)` of a call. A single `=` there is the most common slip: in `filter` it should be `==`, in `mutate` and `agg` it should be `:`.
    fn close_call(&mut self, name: &str) -> R<Span> {
        if self.peek().tok == Tok::Assign {
            let t = self.peek().clone();
            let d = Diag::new("E0100", format!("expected `)`, found {}", describe(&t.tok)), t.span);
            let d = match name {
                "filter" => d.note("equality is written `==`; a single `=` is not an operator").fix(t.span, "==", "MaybeIncorrect"),
                "mutate" | "agg" => d.note("name an output column with `:`, like `total: price * qty`").fix(t.span, ":", "MaybeIncorrect"),
                _ => d.note("a single `=` is not an operator; compare with `==` or name a column with `name: expr`"),
            };
            self.diags.push(d);
            return Err(());
        }
        self.expect(Tok::RParen, "`)`")
    }
    fn expect(&mut self, tok: Tok, what: &str) -> R<Span> {
        if self.peek().tok == tok {
            Ok(self.bump().span)
        } else {
            let t = self.peek().clone();
            self.fail(format!("expected {}, found {}", what, describe(&t.tok)), t.span)
        }
    }
    fn expect_ident(&mut self, what: &str) -> R<(String, Span)> {
        let t = self.peek().clone();
        match t.tok {
            Tok::Ident(s) => {
                self.bump();
                Ok((s, t.span))
            }
            other => self.fail(format!("expected {}, found {}", what, describe(&other)), t.span),
        }
    }
    fn sync(&mut self) {
        while !matches!(self.peek().tok, Tok::Semi | Tok::Eof) {
            self.bump();
        }
        if self.peek().tok == Tok::Semi {
            self.bump();
        }
    }

    fn stmt(&mut self) -> R<Stmt> {
        if self.kw("table") {
            return self.table_stmt();
        }
        if self.kw("let") {
            self.bump();
            let (name, name_span) = self.expect_ident("a variable name")?;
            self.expect(Tok::Assign, "`=`")?;
            let value = self.expr()?;
            return Ok(Stmt::Let { name, name_span, value });
        }
        Ok(Stmt::Expr(self.expr()?))
    }

    fn table_stmt(&mut self) -> R<Stmt> {
        self.bump();
        let (name, name_span) = self.expect_ident("a table name")?;
        self.expect(Tok::LParen, "`(`")?;
        let mut cols = vec![];
        loop {
            if self.peek().tok == Tok::RParen {
                break;
            }
            let (c, cs) = self.expect_ident("a column name")?;
            self.expect(Tok::Colon, "`:`")?;
            let (ty, ts) = self.expect_ident("a type name")?;
            cols.push(ColDecl { name: c, ty, span: cs, ty_span: ts });
            if self.peek().tok == Tok::Comma {
                self.bump();
            } else {
                break;
            }
        }
        self.expect(Tok::RParen, "`)`")?;
        if !self.kw("from") {
            let t = self.peek().clone();
            return self.fail(format!("expected `from`, found {}", describe(&t.tok)), t.span);
        }
        self.bump();
        let t = self.peek().clone();
        match t.tok {
            Tok::Str(path) => {
                self.bump();
                Ok(Stmt::Table { name, name_span, cols, path })
            }
            other => self.fail(format!("expected a file path string, found {}", describe(&other)), t.span),
        }
    }

    fn expr(&mut self) -> R<Expr> {
        let mut lhs = self.or_expr()?;
        while self.peek().tok == Tok::Pipe {
            self.bump();
            let rhs = self.primary()?;
            if !matches!(rhs.kind, ExprKind::Call { .. }) {
                self.diags.push(Diag::new("E0101", "expected a function call after `|>`", rhs.span).note("pipeline steps look like `sort(col)` or `agg(sum(col))`"));
                return Err(());
            }
            let span = lhs.span.to(rhs.span);
            lhs = Expr { kind: ExprKind::Pipe { lhs: Box::new(lhs), rhs: Box::new(rhs) }, span };
        }
        Ok(lhs)
    }

    fn or_expr(&mut self) -> R<Expr> {
        let mut l = self.and_expr()?;
        while self.kw("or") {
            self.bump();
            let r = self.and_expr()?;
            l = mk_bin("or", l, r);
        }
        Ok(l)
    }
    fn and_expr(&mut self) -> R<Expr> {
        let mut l = self.cmp_expr()?;
        while self.kw("and") {
            self.bump();
            let r = self.cmp_expr()?;
            l = mk_bin("and", l, r);
        }
        Ok(l)
    }
    fn cmp_expr(&mut self) -> R<Expr> {
        let l = self.add_expr()?;
        let op = match &self.peek().tok {
            Tok::Lt => "<",
            Tok::Le => "<=",
            Tok::Gt => ">",
            Tok::Ge => ">=",
            Tok::EqEq => "==",
            Tok::Ne => "!=",
            _ => return Ok(l),
        };
        self.bump();
        let r = self.add_expr()?;
        Ok(mk_bin(op, l, r))
    }
    fn add_expr(&mut self) -> R<Expr> {
        let mut l = self.mul_expr()?;
        loop {
            let op = match &self.peek().tok {
                Tok::Plus => "+",
                Tok::Minus => "-",
                _ => break,
            };
            self.bump();
            let r = self.mul_expr()?;
            l = mk_bin(op, l, r);
        }
        Ok(l)
    }
    fn mul_expr(&mut self) -> R<Expr> {
        let mut l = self.unary()?;
        loop {
            let op = match &self.peek().tok {
                Tok::Star => "*",
                Tok::Slash => "/",
                _ => break,
            };
            self.bump();
            let r = self.unary()?;
            l = mk_bin(op, l, r);
        }
        Ok(l)
    }
    fn unary(&mut self) -> R<Expr> {
        let op = if self.peek().tok == Tok::Minus {
            "-"
        } else if self.kw("not") {
            "not"
        } else {
            return self.primary();
        };
        let s = self.bump().span;
        let e = self.unary()?;
        let span = s.to(e.span);
        Ok(Expr { kind: ExprKind::Unary { op, e: Box::new(e) }, span })
    }

    fn primary(&mut self) -> R<Expr> {
        let t = self.peek().clone();
        match t.tok {
            Tok::Int(v) => {
                self.bump();
                Ok(Expr { kind: ExprKind::Int(v), span: t.span })
            }
            Tok::Float(v) => {
                self.bump();
                Ok(Expr { kind: ExprKind::Float(v), span: t.span })
            }
            Tok::Str(s) => {
                self.bump();
                Ok(Expr { kind: ExprKind::Str(s), span: t.span })
            }
            Tok::Ident(name) => {
                if RESERVED.contains(&name.as_str()) {
                    return self.fail(format!("expected an expression, found keyword `{}`", name), t.span);
                }
                self.bump();
                if self.peek().tok == Tok::LParen {
                    self.bump();
                    let args = self.args()?;
                    let end = self.close_call(&name)?;
                    Ok(Expr { kind: ExprKind::Call { name, name_span: t.span, args }, span: t.span.to(end) })
                } else {
                    Ok(Expr { kind: ExprKind::Ident(name), span: t.span })
                }
            }
            Tok::LParen => {
                self.bump();
                let e = self.expr()?;
                let end = self.expect(Tok::RParen, "`)`")?;
                Ok(Expr { kind: e.kind, span: t.span.to(end) })
            }
            other => self.fail(format!("expected an expression, found {}", describe(&other)), t.span),
        }
    }

    fn args(&mut self) -> R<Vec<Arg>> {
        let mut v = vec![];
        loop {
            if self.peek().tok == Tok::RParen {
                break;
            }
            let cand = match &self.peek().tok {
                Tok::Ident(n) => Some(n.clone()),
                _ => None,
            };
            let (mut name, mut name_span) = (None, None);
            if let Some(n) = cand {
                if matches!(self.toks.get(self.pos + 1).map(|t| &t.tok), Some(Tok::Colon)) {
                    name = Some(n);
                    name_span = Some(self.peek().span);
                    self.bump();
                    self.bump();
                }
            }
            let value = self.expr()?;
            v.push(Arg { name, name_span, value });
            if self.peek().tok == Tok::Comma {
                self.bump();
            } else {
                break;
            }
        }
        Ok(v)
    }
}

pub fn parse(src: &str, toks: Vec<Token>) -> (Program, Vec<Diag>) {
    let mut p = Parser { src, toks, pos: 0, diags: vec![] };
    let mut stmts = vec![];
    while p.peek().tok != Tok::Eof {
        match p.stmt() {
            Ok(s) => {
                stmts.push(s);
                if p.peek().tok == Tok::Semi {
                    p.bump();
                } else {
                    let prev_end = p.toks[p.pos.saturating_sub(1)].span.end;
                    let nxt = p.peek().clone();
                    p.diags.push(
                        Diag::new("E0100", format!("expected `;`, found {}", describe(&nxt.tok)), Span::new(prev_end, prev_end))
                            .fix(Span::new(prev_end, prev_end), ";", "MachineApplicable"),
                    );
                    let new_line = nxt.span.start >= prev_end && p.src.get(prev_end..nxt.span.start).is_some_and(|s| s.contains('\n'));
                    let starts = matches!(&nxt.tok, Tok::Ident(w) if w == "let" || w == "table");
                    if !(new_line || starts) {
                        p.sync();
                    }
                }
            }
            Err(()) => p.sync(),
        }
    }
    (Program { stmts }, p.diags)
}
