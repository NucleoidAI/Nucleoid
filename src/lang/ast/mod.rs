//! Source text, the syntax tree it parses to, and how each node is evaluated.
//!
//! [`lexer`] and [`parser`] turn source into [`Expr`] and [`Stmt`], while
//! [`generator`] renders that tree back to canonical source for graph keys.
//! [`Ast`] is a closed enum of expression evaluators, selected by
//! [`Ast::convert`].
//!
//! [`Ast::resolve`] produces a value directly. [`Ast::generate`] renders source
//! for graph keys, not for evaluation. Dependency reads are recorded as they
//! happen in [`crate::lang::evaluation`].

mod analysis;
pub mod array;
pub mod call;
mod consecutive;
mod counting;
mod destructured;
mod direction;
mod elements;
pub mod function;
pub mod generator;
pub mod identifier;
mod json;
pub mod lexer;
pub mod literal;
pub mod new;
pub mod object;
pub mod operator;
pub mod parameter;
pub mod parser;
mod plural;
pub mod quantified;
mod quantifier;
pub mod reason;
mod refutation;
mod set_operation;
mod solve;
mod subscript;
pub mod template;
mod together;
mod transitive;
mod typed;
pub mod version;
mod version_selector;

pub use counting::Counting;
pub use destructured::ListPattern;
pub use direction::Direction;
pub use elements::ForClause;
pub use parameter::ParameterDefault;
pub use parser::{Program, parse, parse_expression, parse_program};
pub use plural::BinderGroup;
pub use quantifier::Quantifier;
pub use set_operation::SetOperation;
pub use solve::Unknown;
pub use subscript::Axis;
pub use transitive::Repetition;
pub use version_selector::VersionSelector;

use std::sync::Arc;

use crate::reasoning::Stage;
pub(crate) use analysis::{
    collect_assigned_names, collect_read_roots, conditional_class_reference,
    find_class_reference_statement,
};
pub(crate) use elements::{Fold, Folded};
pub(crate) use refutation::{Binding, Decision};
pub(crate) use together::{excluded, refusal};
pub use typed::Ast;

pub(crate) const EVENT_PLACE: &str = "An event rule can stand only at the top level";

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Assign {
        target: Expr,
        value: Expr,
    },
    ValueAssign {
        target: Expr,
        value: Expr,
    },
    NullishValueAssign {
        target: Expr,
        value: Expr,
    },
    TruthyValueAssign {
        target: Expr,
        value: Expr,
    },
    Expression(Expr),
    If {
        condition: Expr,
        consequent: Vec<Stmt>,
        alternate: Option<Box<Stmt>>,
    },
    Block(Vec<Stmt>),
    Defer(Vec<Stmt>),
    Together(Vec<Stmt>),
    Class(ClassDecl),
    Function(Arc<Function>),
    For {
        variable: String,
        iterable: Expr,
        body: Vec<Stmt>,
    },
    ForEntries {
        key: String,
        value: String,
        iterable: Expr,
        body: Vec<Stmt>,
    },
    While {
        condition: Expr,
        body: Vec<Stmt>,
    },
    Repeat {
        count: Expr,
        body: Vec<Stmt>,
    },
    RepeatUntil {
        body: Vec<Stmt>,
        condition: Expr,
    },
    RepeatAs {
        count: Expr,
        name: String,
        body: Vec<Stmt>,
    },
    Return(Option<Expr>),
    Throw(Expr),
    Rethrow,
    Delete(Expr),
    Try {
        body: Vec<Stmt>,
        parameter: String,
        catch: Vec<Stmt>,
    },
    TryFinally {
        body: Vec<Stmt>,
        parameter: String,
        catch: Vec<Stmt>,
        finally: Vec<Stmt>,
    },
    /// A declaration with a type but no definition, such as `a: int`.
    Declaration {
        name: String,
        type_name: String,
    },
    Pass,
    Suppose {
        target: Option<Expr>,
        body: Vec<Stmt>,
    },
    Solve {
        unknowns: Vec<Unknown>,
        goal: Expr,
    },
    Optimize {
        direction: Direction,
        unknowns: Vec<Unknown>,
        value: Expr,
    },
    Theorem {
        name: String,
        proposition: Expr,
    },
    Example {
        proposition: Expr,
    },
    When {
        condition: Expr,
        body: Vec<Stmt>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClassDecl {
    pub name: String,
    pub parent: Option<String>,
    pub parameters: Vec<Parameter>,
    pub fields: Vec<Parameter>,
    pub constructor: Vec<Stmt>,
    pub methods: Vec<Arc<Function>>,
}

#[derive(Clone, PartialEq)]
pub struct Parameter {
    pub name: String,
    pub type_name: Option<String>,
    /// A scalar literal used only when the argument position/key is absent.
    pub default: Option<ParameterDefault>,
    /// The final parenthesized formal collects remaining positional values.
    pub rest: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: Option<String>,
    pub parameters: Vec<Parameter>,
    pub body: FunctionBody,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FunctionBody {
    Expression(Box<Expr>),
    Block(Vec<Stmt>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Template(Vec<TemplatePart>),
    Interpolated(Vec<TemplatePart>),
    Regex(String),
    Identifier(String),
    /// A class reference written as `$Person`.
    ClassRef(String),
    /// A resolved object, used when a statement is rebuilt for the graph so it
    /// re-runs against the same object rather than re-resolving a path.
    ObjectRef(String),
    This,
    Super(Vec<Expr>),
    Member {
        object: Box<Expr>,
        property: String,
    },
    Transitive {
        object: Box<Expr>,
        property: String,
        repetition: Repetition,
    },
    TransitiveGroup {
        object: Box<Expr>,
        properties: Vec<String>,
        repetition: Repetition,
    },
    Pick {
        object: Box<Expr>,
        properties: Vec<String>,
    },
    Version {
        reference: Box<Expr>,
        selector: VersionSelector,
    },
    Index {
        object: Box<Expr>,
        index: Box<Expr>,
    },
    Slice {
        object: Box<Expr>,
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
    },
    SteppedSlice {
        object: Box<Expr>,
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
        step: Option<Box<Expr>>,
    },
    Subscript {
        object: Box<Expr>,
        axes: Vec<Axis>,
    },
    Call {
        callee: Box<Expr>,
        arguments: Vec<Expr>,
    },
    Unary {
        operator: UnaryOp,
        operand: Box<Expr>,
    },
    Binary {
        operator: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Logical {
        operator: LogicalOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// `condition ? consequent : alternate`, also written
    /// `consequent if condition else alternate` (NUC 59). The condition is
    /// evaluated once, then exactly one branch.
    Conditional {
        condition: Box<Expr>,
        consequent: Box<Expr>,
        alternate: Box<Expr>,
    },
    ConditionalMember {
        value: Box<Expr>,
        condition: Box<Expr>,
    },
    List(Vec<Expr>),
    ObjectLiteral(Vec<(String, Expr)>),
    SpreadObject(Vec<ObjectEntry>),
    Function(Arc<Function>),
    Destructured {
        patterns: Vec<ListPattern>,
        body: Box<FunctionBody>,
    },
    Assign {
        target: Box<Expr>,
        value: Box<Expr>,
    },
    Delete(Box<Expr>),
    Throw(Box<Expr>),
    Reason {
        stage: Stage,
        source: Box<Expr>,
    },
    Depth {
        source: Box<Expr>,
        limit: Box<Expr>,
    },
    Path {
        source: Box<Expr>,
        target: Box<Expr>,
    },
    Combine {
        operation: SetOperation,
        source: Box<Expr>,
        other: Box<Expr>,
    },
    Union {
        source: Box<Expr>,
        other: Box<Expr>,
    },
    Xor {
        source: Box<Expr>,
        other: Box<Expr>,
    },
    Model,
    Quantified {
        quantifier: Quantifier,
        binder: String,
        collection: Box<Expr>,
        condition: Box<Expr>,
    },
    Counted {
        counting: Counting,
        count: Box<Expr>,
        binder: String,
        collection: Box<Expr>,
        condition: Box<Expr>,
    },
    Plural {
        groups: Vec<BinderGroup>,
        condition: Box<Expr>,
    },
    Consecutive {
        quantifier: Quantifier,
        binders: Vec<String>,
        collection: Box<Expr>,
        condition: Box<Expr>,
    },
    Elements {
        element: Box<Expr>,
        clauses: Vec<ForClause>,
    },
    /// `NOUN of OPERAND` (NUC 75): a list query named by a noun, written as a
    /// prefix operator. It means exactly the method call `OPERAND.NOUN()` and
    /// evaluates through it; only its rendering keeps the written form.
    Of {
        noun: Noun,
        operand: Box<Expr>,
    },
    Enum(Vec<EnumMember>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumMember {
    pub name: String,
    pub value: ParameterDefault,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ObjectEntry {
    Property(String, Expr),
    Spread(Expr),
}

impl ObjectEntry {
    #[must_use]
    pub fn value(&self) -> &Expr {
        match self {
            ObjectEntry::Property(_, value) | ObjectEntry::Spread(value) => value,
        }
    }
}

/// The list queries named by a noun, which `NOUN of OPERAND` names. Queries
/// named by a verb, such as `sort` or `push`, keep the method call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Noun {
    Sum,
    Max,
    Min,
    Mode,
}

impl Noun {
    /// The noun as written, which is also the name of the method that
    /// `NOUN of OPERAND` calls as `OPERAND.NOUN()`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Noun::Sum => "sum",
            Noun::Max => "max",
            Noun::Min => "min",
            Noun::Mode => "mode",
        }
    }

    /// The noun `name` spells exactly, or `None` for every other name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Noun> {
        match name {
            "sum" => Some(Noun::Sum),
            "max" => Some(Noun::Max),
            "min" => Some(Noun::Min),
            "mode" => Some(Noun::Mode),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TemplatePart {
    Literal(String),
    Expression(Expr),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Not,
    Negate,
    Plus,
    TypeOf,
    /// Identity evaluation with explicit grouping in canonical source. Used
    /// only for assignment-shaped call arguments that were not bare labels.
    Positional,
    Word,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    Power,
    Equal,
    NotEqual,
    StrictEqual,
    StrictNotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Is,
    IsNot,
    In,
    NotIn,
    Range,
    RangeInclusive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogicalOp {
    And,
    Or,
    Coalesce,
}
