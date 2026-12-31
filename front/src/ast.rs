use crate::diag::Span;

#[derive(Clone, Debug)]
pub struct ColDecl {
    pub name: String,
    pub ty: String,
    pub span: Span,
    pub ty_span: Span,
}

#[derive(Clone, Debug)]
pub struct Arg {
    pub name: Option<String>,
    pub name_span: Option<Span>,
    pub value: Expr,
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    Ident(String),
    Int(i64),
    Float(f64),
    Str(String),
    Call { name: String, name_span: Span, args: Vec<Arg> },
    Pipe { lhs: Box<Expr>, rhs: Box<Expr> },
    Bin { op: &'static str, l: Box<Expr>, r: Box<Expr> },
    Unary { op: &'static str, e: Box<Expr> },
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Table { name: String, name_span: Span, cols: Vec<ColDecl>, path: String },
    Let { name: String, name_span: Span, value: Expr },
    Expr(Expr),
}

#[derive(Clone, Debug)]
pub struct Program {
    pub stmts: Vec<Stmt>,
}

impl Expr {
    pub fn show(&self) -> String {
        match &self.kind {
            ExprKind::Ident(n) => n.clone(),
            ExprKind::Int(v) => v.to_string(),
            ExprKind::Float(v) => format!("{:?}", v),
            ExprKind::Str(s) => format!("{:?}", s),
            ExprKind::Call { name, args, .. } => format!(
                "{}({})",
                name,
                args.iter()
                    .map(|a| match &a.name {
                        Some(n) => format!("{}: {}", n, a.value.show()),
                        None => a.value.show(),
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            ExprKind::Pipe { lhs, rhs } => format!("{} |> {}", lhs.show(), rhs.show()),
            ExprKind::Bin { op, l, r } => format!("({} {} {})", l.show(), op, r.show()),
            ExprKind::Unary { op, e } => format!("{}{}{}", op, if *op == "not" { " " } else { "" }, e.show()),
        }
    }
}
