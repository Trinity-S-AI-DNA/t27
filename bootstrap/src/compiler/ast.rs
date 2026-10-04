use super::*;

// ============================================================================
// AST Node Types (from parser.t27)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum NodeKind {
    Module,
    UseDecl,
    ConstDecl,
    EnumDecl,
    EnumVariant,
    StructDecl,
    FnDecl,
    InvariantBlock,
    TestBlock,
    BenchBlock,
    ExprLiteral,
    ExprIdentifier,
    ExprEnumValue,
    ExprCall,
    ExprFieldAccess,
    ExprSwitch,
    ExprBinary,
    ExprUnary,
    ExprReturn,
    ExprIndex,
    ExprIf,
    ExprStructLit,
    ExprArrayLiteral,
    ExprTuple,
    ExprCast,
    ExprRange, // start..end
    // Statement nodes for fn bodies
    StmtLocal,  // const x = expr; or var x: T = expr;
    StmtAssign, // x = expr; or x.field = expr;
    StmtIf,     // if (...) { ... } else if (...) { ... } else { ... }
    StmtWhile,  // while (cond) { ... }
    StmtFor,    // for (iter) |capture| { ... }
    StmtForRange, // for i in start..end { ... }
    StmtBreak,
    StmtContinue,
    StmtExpr, // bare expression statement: func(a, b);
}

#[derive(Debug, Clone, Serialize)]
#[allow(dead_code)]
pub struct Node {
    pub kind: NodeKind,
    pub name: String,
    pub value: String,
    pub extra_type: String,
    pub extra_field: String,
    pub extra_size: String,
    pub extra_kind: String,
    pub extra_op: String,
    pub extra_pragma: String,
    pub extra_pub: bool,
    pub extra_mutable: bool,
    pub extra_return_type: String,
    pub params: Vec<(String, String)>,
    pub line: u32,
    pub children: Vec<Node>,
}

impl Default for Node {
    fn default() -> Self {
        Self {
            kind: NodeKind::ExprLiteral,
            name: String::new(),
            value: String::new(),
            extra_type: String::new(),
            extra_field: String::new(),
            extra_size: String::new(),
            extra_kind: String::new(),
            extra_op: String::new(),
            extra_pragma: String::new(),
            extra_pub: false,
            extra_mutable: false,
            extra_return_type: String::new(),
            params: Vec::new(),
            line: 0,
            children: Vec::new(),
        }
    }
}

impl Node {
    pub fn new(kind: NodeKind) -> Self {
        Self {
            kind,
            name: String::new(),
            value: String::new(),
            extra_type: String::new(),
            extra_field: String::new(),
            extra_size: String::new(),
            extra_kind: String::new(),
            extra_op: String::new(),
            extra_pragma: String::new(),
            extra_pub: false,
            extra_mutable: false,
            extra_return_type: String::new(),
            params: Vec::new(),
            line: 0,
            children: Vec::new(),
        }
    }

    #[allow(dead_code)]
    pub fn with_child(mut self, child: Node) -> Self {
        self.children.push(child);
        self
    }
}
