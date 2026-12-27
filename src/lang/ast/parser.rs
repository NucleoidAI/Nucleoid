mod abbreviations;
mod argument_rows;
mod assignment_values;
mod at_variable;
mod axes;
mod binder_groups;
mod braces;
mod class;
mod comprehension;
mod consecutives;
mod control;
mod counted;
mod cursor;
mod descriptions;
mod destructuring;
mod distincts;
mod double_stars;
mod enumeration;
mod equals;
mod expression;
mod function;
mod guards;
mod implicit;
mod indexed;
mod interpolated;
mod is_assignment;
mod list;
mod majorities;
mod member_values;
mod members;
mod nones;
mod operator_functions;
mod optimizes;
mod ordinals;
mod path_groups;
mod paths;
mod patterns;
mod percentages;
mod picks;
mod plurals;
mod postfix;
mod precedence;
mod predicate;
mod primary;
mod range;
mod receiver;
mod return_values;
mod rows;
mod run;
mod searches;
mod section;
mod self_parameter;
mod solves;
mod source;
mod statement;
mod tallies;
mod template;
mod tentative;
mod thens;
mod throws;
mod together;
mod uniqueness;

use std::collections::{BTreeMap, HashMap};

use super::lexer::{Keyword, MustacheString, Spanned, Token};
use crate::error::{Error, Position, Result};
use crate::lang::ast::{
    BinaryOp, BinderGroup, Expr, ListPattern, LogicalOp, Parameter, ParameterDefault, Quantifier,
    Stmt, Unknown,
};
use crate::reasoning::Stage;
use at_variable::Rejection;
use braces::{Memos, Origin};
use implicit::Targets;
use is_assignment::Items;
use list::ListSeparators;
use members::MemberConditions;
use primary::ObjectValues;
use range::{Ranges, Reservation};
use receiver::{Dots, Receiver};
use run::Run;
use searches::Header;
use section::Sections;
use self_parameter::Selves;
use source::StageReadings;
use tentative::Prefixes;
use thens::Thens;
use together::Events;

pub(crate) use class::initializer;
pub use thens::clause_tokens;

/// A parsed program: its statements, and where each top-level statement began.
/// The positions are what places a runtime error in the source.
#[derive(Debug)]
pub struct Program {
    pub statements: Vec<Stmt>,
    pub positions: Vec<Position>,
}

pub fn parse_program(source: &str) -> Result<Program> {
    Parser::from_source(source)?.attempt(Parser::program)
}

pub fn parse(source: &str) -> Result<Vec<Stmt>> {
    Ok(parse_program(source)?.statements)
}

pub fn parse_expression(source: &str) -> Result<Expr> {
    Parser::from_source(source)?
        .attempt(|parser| parser.leading_expression(ExpressionContext::Standalone))
}

fn furthest(accepted: Error, retried: Error) -> Error {
    let further = match (accepted.position(), retried.position()) {
        (Some(first), Some(second)) => (second.line, second.column) > (first.line, first.column),
        _ => false,
    };
    if further { retried } else { accepted }
}

const EVERY_INSIDE_IF: &str = "Use all instead of every inside if";
const QUANTIFIER_WORDS: [&str; 3] = ["all", "every", "any"];

/// How deeply expressions and blocks may nest. Recursive descent uses the
/// stack, so the limit is what keeps a pathological source from overflowing it.
pub(crate) const MAX_NESTING: usize = 64;

pub(crate) const EXPRESSIONS_TOO_DEEP: &str = "Expressions are nested too deeply";
const STATEMENTS_TOO_DEEP: &str = "Statements are nested too deeply";

/// How many operands one chain of operators may have. Chains are built
/// iteratively so they escape `MAX_NESTING`, but they still produce a deep tree
/// that later walks recurse over.
const MAX_CHAIN: usize = 128;

const MAX_DESTRUCTURING_TARGETS: usize = 128;

/// Compound syntax selects an existing operator or member chain, never a new
/// runtime path.
#[derive(Clone, Copy)]
enum CompoundOp {
    Arithmetic(BinaryOp),
    Logical(LogicalOp),
    Member,
}

#[derive(Clone, Copy)]
enum ArgumentContext {
    PotentialConstructor,
    Ordinary,
}

/// What may legally follow the expression being parsed. Contextual spellings
/// consult it so that a following `:` keeps its accepted owner. Operands,
/// assignment values, conditional alternates and arrow or lambda bodies
/// inherit it; an expression nested in brackets, braces or call arguments
/// selects its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExpressionContext {
    /// Statements, grouping, list items, call arguments and slice ends.
    Ordinary,
    /// An object-literal value, where a following `name:` starts the next
    /// comma-free property (NUC 44).
    ObjectValue,
    /// An `if`, `else` or `for` header, a subscript start (an index or slice
    /// start), a conditional's consequent or a Python-style condition, whose
    /// top-level `:` or `else` belongs to the enclosing construct.
    Clause,
    /// A template, f-string or string template interpolation. A template
    /// literal ignores the tokens after its expression, so a top-level
    /// `lambda` and a Python-style `if` keep their accepted readings.
    Interpolation,
    ComprehensionSource,
    Standalone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lists {
    Literals,
    Comprehensions,
}

struct Parser {
    tokens: Vec<Spanned>,
    line_starts: Vec<Position>,
    line_breaks: Vec<Position>,
    list_separators: ListSeparators,
    object_values: ObjectValues,
    additional_stage: Option<Stage>,
    stage_readings: StageReadings,
    position: usize,
    depth: usize,
    context: ExpressionContext,
    words: bool,
    lists: Lists,
    items: Items,
    enclosed: bool,
    in_class: bool,
    handler: throws::Handler,
    dots: Dots,
    receiver: Receiver,
    class: Option<String>,
    implicit_head: Option<usize>,
    targets: Targets,
    selves: Selves,
    sections: Sections,
    ranges: Ranges,
    run: Run,
    reservation: Reservation,
    operand: Option<Expr>,
    comparison_end: Option<usize>,
    /// Python-style conditional attempts by `if` token position and nesting
    /// depth, which together decide one: the qualified condition and the
    /// position after its `else`, or `None`. A re-parse of the same source
    /// reuses an outcome instead of parsing the condition again.
    python_conditions: HashMap<(usize, usize), Option<PythonCondition>>,
    variable_conditions: HashMap<(usize, usize), Option<PythonCondition>>,
    item_conditions: HashMap<(usize, usize), Option<PythonCondition>>,
    member_conditions: MemberConditions,
    at_variables: BTreeMap<usize, Rejection>,
    suppose_premises: HashMap<(usize, usize), Option<SupposePremise>>,
    while_conditions: HashMap<(usize, usize), Option<LoopCondition>>,
    counted_prefixes: Prefixes<(Expr, String, Expr)>,
    binder_prefixes: Prefixes<(Quantifier, String, Expr)>,
    consecutive_prefixes: Prefixes<(Vec<String>, Expr)>,
    plural_prefixes: Prefixes<Vec<BinderGroup>>,
    indexed_prefixes: Prefixes<(Expr, String)>,
    search_prefixes: Prefixes<Vec<Unknown>>,
    direct_conditions: Prefixes<()>,
    solve_header: Header,
    thens: Thens,
    events: Events,
    if_statements: usize,
    guarded_assignment_depth: Option<usize>,
    misplaced_every: Option<Position>,
    mustaches: Vec<MustacheString>,
    memos: Memos,
    origin: Origin,
}

/// A qualified Python-style condition and the position after its `else`.
#[derive(Clone)]
struct PythonCondition {
    condition: Expr,
    end: usize,
    misplaced_every: Option<Position>,
}

#[derive(Clone)]
struct SupposePremise {
    premise: Expr,
    end: usize,
    misplaced_every: Option<Position>,
}

#[derive(Clone)]
struct LoopCondition {
    condition: Expr,
    colon: usize,
    misplaced_every: Option<Position>,
}

#[derive(Clone, Copy)]
enum FunctionSpelling {
    Def,
    Function,
}

#[derive(Default)]
struct ParameterList {
    parameters: Vec<Parameter>,
    initializers: Vec<Stmt>,
    patterns: Vec<ListPattern>,
}

enum ScalarLiteral {
    Value(ParameterDefault),
    NotFinite,
    Missing,
}

impl Parser {
    fn new(tokens: Vec<Spanned>) -> Self {
        Parser {
            tokens,
            line_starts: Vec::new(),
            line_breaks: Vec::new(),
            list_separators: ListSeparators::Commas,
            object_values: ObjectValues::Colons,
            additional_stage: None,
            stage_readings: StageReadings::default(),
            position: 0,
            depth: 0,
            context: ExpressionContext::Ordinary,
            words: false,
            lists: Lists::Literals,
            items: Items::Plain,
            enclosed: false,
            in_class: false,
            handler: throws::Handler::Absent,
            dots: Dots::Accepted,
            receiver: Receiver::Absent,
            class: None,
            implicit_head: None,
            targets: Targets::Accepted,
            selves: Selves::Accepted,
            sections: Sections::Accepted,
            ranges: Ranges::Accepted,
            run: Run::ACCEPTED,
            reservation: Reservation::Open,
            operand: None,
            comparison_end: None,
            python_conditions: HashMap::new(),
            variable_conditions: HashMap::new(),
            item_conditions: HashMap::new(),
            member_conditions: HashMap::new(),
            at_variables: BTreeMap::new(),
            suppose_premises: HashMap::new(),
            while_conditions: HashMap::new(),
            counted_prefixes: HashMap::new(),
            binder_prefixes: HashMap::new(),
            consecutive_prefixes: HashMap::new(),
            plural_prefixes: HashMap::new(),
            indexed_prefixes: HashMap::new(),
            search_prefixes: HashMap::new(),
            direct_conditions: HashMap::new(),
            solve_header: Header::Absent,
            thens: Thens::default(),
            events: Events::default(),
            if_statements: 0,
            guarded_assignment_depth: None,
            misplaced_every: None,
            mustaches: Vec::new(),
            memos: Memos::default(),
            origin: Origin::default(),
        }
    }

    fn attempt_selves<T>(&mut self, parse: &impl Fn(&mut Self) -> Result<T>) -> Result<T> {
        let accepted = match self.attempt_readings(parse) {
            Ok(parsed) => return Ok(parsed),
            Err(error) => error,
        };
        if !self.mentions_self_parameters() {
            return Err(accepted);
        }
        *self = Parser {
            selves: Selves::Dropped,
            ..self.rewound()
        };
        self.attempt_readings(parse).map_err(|_| accepted)
    }

    fn attempt_readings<T>(&mut self, parse: &impl Fn(&mut Self) -> Result<T>) -> Result<T> {
        let accepted = match self.attempt_accepted(parse) {
            Ok(parsed) => return self.settle(parsed),
            Err(error) => error,
        };
        if !self.mentions_receivers() && !self.mentions_templates() {
            return Err(accepted);
        }
        let words = self.mentions_words();
        let lists = if self.mentions_comprehensions() {
            Lists::Comprehensions
        } else {
            Lists::Literals
        };
        *self = Parser {
            words,
            lists,
            dots: Dots::Receivers,
            targets: self.origin.targets.received(),
            ..self.rewound()
        };
        let parsed = parse(self).map_err(|reread| furthest(accepted, reread))?;
        self.settle(parsed)
    }

    fn attempt_accepted<T>(&mut self, parse: &impl Fn(&mut Self) -> Result<T>) -> Result<T> {
        let accepted = self.attempt_words(parse);
        if accepted.is_ok() || !self.mentions_comprehensions() {
            return accepted;
        }
        *self = Parser {
            lists: Lists::Comprehensions,
            ..self.rewound()
        };
        self.attempt_words(parse)
    }

    fn attempt_words<T>(&mut self, parse: &impl Fn(&mut Self) -> Result<T>) -> Result<T> {
        let accepted = match parse(self) {
            Ok(parsed) => return Ok(parsed),
            Err(error) => error,
        };
        if !self.mentions_words() {
            return Err(accepted);
        }
        *self = Parser {
            words: true,
            lists: self.lists,
            ..self.rewound()
        };
        parse(self).map_err(|retried| furthest(accepted, retried))
    }

    fn settle<T>(&self, parsed: T) -> Result<T> {
        debug_assert_eq!(self.if_statements, self.origin.if_statements);
        match self.misplaced_every {
            Some(position) => Err(Error::syntax(EVERY_INSIDE_IF).at(position)),
            None => Ok(parsed),
        }
    }

    fn tentatively<T>(&mut self, parse: impl FnOnce(&mut Self) -> T) -> (T, Option<Position>) {
        let outer = self.misplaced_every.take();
        let if_statements = self.if_statements;
        let parsed = parse(self);
        debug_assert!(self.if_statements >= if_statements);
        self.if_statements = if_statements;
        (parsed, std::mem::replace(&mut self.misplaced_every, outer))
    }

    fn adopt(&mut self, misplaced_every: Option<Position>) {
        self.misplaced_every = self.misplaced_every.or(misplaced_every);
    }

    fn misplace_every(&mut self) {
        if self.misplaced_every.is_none() {
            self.misplaced_every = Some(self.here());
        }
    }

    fn mentions_comprehensions(&self) -> bool {
        self.tokens.iter().any(|spanned| {
            spanned.token == Token::Keyword(Keyword::For) || spanned.token.template_text().is_some()
        })
    }

    pub(super) fn mentions_quantifiers(&self) -> bool {
        let opens = self.tokens.windows(3).any(|tokens| {
            matches!(tokens, [word, binder, keyword]
                if Quantifier::starting(&word.token, &binder.token, &keyword.token).is_some())
        });
        opens
            || QUANTIFIER_WORDS
                .into_iter()
                .any(|word| self.templates_mention(word))
    }

    pub(super) fn templates_mention(&self, text: &str) -> bool {
        self.tokens.iter().any(|spanned| {
            spanned
                .token
                .template_text()
                .is_some_and(|raw| raw.contains(text))
        })
    }

    fn mentions_words(&self) -> bool {
        self.tokens.iter().any(|spanned| match &spanned.token {
            Token::Identifier(name) => name == "is",
            token => token.template_text().is_some(),
        })
    }

    fn leading_expression(&mut self, context: ExpressionContext) -> Result<Expr> {
        self.skip_separators();
        self.expression_in(context)
    }

    fn within<T>(
        &mut self,
        enclosed: bool,
        parse: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let outer = std::mem::replace(&mut self.enclosed, enclosed);
        let result = parse(self);
        self.enclosed = outer;
        result
    }

    fn word_comparison(&self) -> Option<BinaryOp> {
        let qualifies = self.words
            && self.enclosed
            && matches!(self.peek(), Token::Identifier(name) if name == "is")
            && !(self.context == ExpressionContext::ObjectValue
                && self.peek_at(1) == &Token::Colon);
        qualifies.then(|| match self.peek_at(1) {
            Token::Keyword(Keyword::Not) => BinaryOp::IsNot,
            _ => BinaryOp::Is,
        })
    }
}

#[cfg(test)]
mod tests;
