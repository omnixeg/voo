use crate::ast::Expr;

#[derive(Clone, Debug)]
pub struct AggSpec {
    pub name: String,
    pub func: String,
    pub cols: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum Plan {
    Scan { table: String, path: String, cols: Vec<String> },
    Filter { input: Box<Plan>, pred: String, expr: Expr },
    Sort { input: Box<Plan>, keys: Vec<(String, bool)> },
    Aggregate { input: Box<Plan>, keys: Vec<String>, aggs: Vec<String>, specs: Vec<AggSpec> },
    Limit { input: Box<Plan>, n: i64 },
    Select { input: Box<Plan>, cols: Vec<String> },
    Mutate { input: Box<Plan>, cols: Vec<(String, String, Expr)> },
    Write { input: Box<Plan>, path: String },
}

impl Plan {
    fn input(&self) -> Option<&Plan> {
        match self {
            Plan::Scan { .. } => None,
            Plan::Filter { input, .. }
            | Plan::Sort { input, .. }
            | Plan::Aggregate { input, .. }
            | Plan::Limit { input, .. }
            | Plan::Select { input, .. }
            | Plan::Mutate { input, .. }
            | Plan::Write { input, .. } => Some(input),
        }
    }
    fn label(&self) -> String {
        match self {
            Plan::Scan { table, path, cols } => format!("Scan {} from {:?} [{}]", table, path, cols.join(", ")),
            Plan::Filter { pred, .. } => format!("Filter {}", pred),
            Plan::Sort { keys, .. } => format!("Sort [{}]", keys.iter().map(|(k, d)| format!("{} {}", k, if *d { "desc" } else { "asc" })).collect::<Vec<_>>().join(", ")),
            Plan::Aggregate { keys, aggs, .. } => format!("Aggregate keys=[{}] aggs=[{}]", keys.join(", "), aggs.join(", ")),
            Plan::Limit { n, .. } => format!("Limit {}", n),
            Plan::Select { cols, .. } => format!("Select [{}]", cols.join(", ")),
            Plan::Mutate { cols, .. } => format!("Mutate [{}]", cols.iter().map(|(n, _, e)| format!("{} = {}", n, e.show())).collect::<Vec<_>>().join(", ")),
            Plan::Write { path, .. } => format!("Write {:?}", path),
        }
    }
    pub fn explain(&self) -> String {
        let mut chain = vec![];
        let mut cur = Some(self);
        while let Some(p) = cur {
            chain.push(p);
            cur = p.input();
        }
        chain.iter().enumerate().map(|(i, p)| format!("{}{}{}\n", "  ".repeat(i), if i > 0 { "-> " } else { "" }, p.label())).collect()
    }
}
