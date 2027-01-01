mod axes;
mod consecutives;
mod elements;
mod members;
mod plurals;

use std::fmt;

use super::words::branch_words;
use super::{
    groups_power_exponent, join, path_operand, power_operand, write_binary, write_callable,
    write_interpolated, write_logical, write_object_literal, write_of, write_spread_object,
    write_template, write_unary,
};
use crate::lang::ast::reason::{self, Link};
use crate::lang::ast::{BinaryOp, Expr, LogicalOp, Quantifier, UnaryOp};
use crate::reasoning::Stage;

const PERCENT: &str = "%";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Items {
    Words,
    Plain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Plain,
    Region(Items),
    Position(Items),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Assignments {
    Labels,
    Expressions,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Shown<'a> {
    pub(super) expression: &'a Expr,
    pub(super) mode: Mode,
}

impl<'a> Shown<'a> {
    pub(super) fn plain(expression: &'a Expr) -> Self {
        Shown {
            expression,
            mode: Mode::Plain,
        }
    }

    pub(super) fn inner(self, expression: &'a Expr) -> Self {
        let mode = match self.mode {
            Mode::Plain => Mode::Plain,
            Mode::Region(items) | Mode::Position(items) => Mode::Region(items),
        };
        Shown { expression, mode }
    }

    pub(super) fn item(self, expression: &'a Expr) -> Self {
        match self.mode {
            Mode::Region(Items::Words) | Mode::Position(Items::Words) => Shown {
                expression,
                mode: Mode::Position(Items::Words),
            },
            Mode::Plain | Mode::Region(Items::Plain) | Mode::Position(Items::Plain) => {
                self.inner(expression)
            }
        }
    }

    fn grouped(self, expression: &'a Expr) -> Base<'a> {
        Base(self.inner(expression))
    }

    fn arguments(
        self,
        f: &mut fmt::Formatter<'_>,
        arguments: &'a [Expr],
        assignments: Assignments,
    ) -> fmt::Result {
        for (index, argument) in arguments.iter().enumerate() {
            if index > 0 {
                f.write_str(",")?;
            }
            match argument {
                Expr::Assign { target, value }
                    if assignments == Assignments::Labels
                        && matches!(target.as_ref(), Expr::Identifier(_)) =>
                {
                    write!(f, "{target}={}", self.item(value))?;
                }
                argument => write!(f, "{}", self.inner(argument))?,
            }
        }
        Ok(())
    }

    fn name(self, f: &mut fmt::Formatter<'_>, name: &str) -> fmt::Result {
        match self.mode {
            Mode::Position(_) => write!(f, "({name})"),
            Mode::Plain | Mode::Region(_) => f.write_str(name),
        }
    }

    fn version(self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Expr::Version {
            reference,
            selector,
        } = self.expression
        else {
            return Ok(());
        };
        write!(f, "{}@{selector}", self.grouped(reference))
    }

    fn member(self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.expression {
            Expr::Member { object, property } => write!(f, "{}.{property}", self.grouped(object)),
            Expr::Pick { object, properties } if axes::bare(object) => {
                write!(f, "{}.{{{}}}", self.grouped(object), join(properties))
            }
            Expr::Pick { object, properties } => {
                write!(f, "({}).{{{}}}", self.inner(object), join(properties))
            }
            _ => Ok(()),
        }
    }

    fn transitive(self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.expression {
            Expr::Transitive {
                object,
                property,
                repetition,
            } => write!(
                f,
                "{}.{property}{}",
                self.grouped(object),
                repetition.as_str()
            ),
            Expr::TransitiveGroup {
                object,
                properties,
                repetition,
            } => write!(
                f,
                "{}.({}){}",
                self.grouped(object),
                join(properties),
                repetition.as_str()
            ),
            _ => Ok(()),
        }
    }

    fn delete(self, f: &mut fmt::Formatter<'_>, operand: &'a Expr) -> fmt::Result {
        f.write_str("delete ")?;
        path_operand(f, self.inner(operand))
    }

    fn index(self, f: &mut fmt::Formatter<'_>, object: &'a Expr, index: &'a Expr) -> fmt::Result {
        write!(f, "{}[{}]", self.grouped(object), self.inner(index))
    }

    fn slice(self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.expression {
            Expr::Slice { object, start, end } => {
                write!(f, "{}[", self.grouped(object))?;
                self.bounds(f, &[start.as_deref(), end.as_deref()])?;
            }
            Expr::SteppedSlice {
                object,
                start,
                end,
                step,
            } => {
                write!(f, "{}[", self.grouped(object))?;
                self.bounds(f, &[start.as_deref(), end.as_deref(), step.as_deref()])?;
            }
            _ => return Ok(()),
        }
        f.write_str("]")
    }

    fn super_call(self, f: &mut fmt::Formatter<'_>, arguments: &'a [Expr]) -> fmt::Result {
        f.write_str("super(")?;
        self.arguments(f, arguments, Assignments::Labels)?;
        f.write_str(")")
    }

    fn call(
        self,
        f: &mut fmt::Formatter<'_>,
        callee: &'a Expr,
        arguments: &'a [Expr],
    ) -> fmt::Result {
        let assignments = match callee {
            Expr::Identifier(_) => Assignments::Labels,
            _ => Assignments::Expressions,
        };
        write!(f, "{}(", self.grouped(callee))?;
        self.arguments(f, arguments, assignments)?;
        f.write_str(")")
    }

    fn binary(
        self,
        f: &mut fmt::Formatter<'_>,
        operator: BinaryOp,
        left: &'a Expr,
        right: &'a Expr,
    ) -> fmt::Result {
        write_binary(f, operator, self.inner(left), self.inner(right))
    }

    fn logical(
        self,
        f: &mut fmt::Formatter<'_>,
        operator: LogicalOp,
        left: &'a Expr,
        right: &'a Expr,
    ) -> fmt::Result {
        write_logical(f, operator, self.inner(left), self.inner(right))
    }

    fn list(self, f: &mut fmt::Formatter<'_>, items: &'a [Expr]) -> fmt::Result {
        f.write_str("[")?;
        fmt::Display::fmt(&join(items.iter().map(|item| self.item(item))), f)?;
        f.write_str("]")
    }

    fn link(self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some((link, source)) = reason::split(self.expression) else {
            return Ok(());
        };
        match link {
            Link::Stage(stage) => self.reason(f, stage, source),
            Link::Depth(limit) => self.stage(f, source, "depth", limit),
            Link::Path(target) => self.stage(f, source, "path", target),
            Link::Combine(operation, other) => self.stage(f, source, operation.as_str(), other),
            Link::Union(other) => self.stage(f, source, "union", other),
            Link::Xor(other) => self.stage(f, source, "xor", other),
        }
    }

    fn reason(self, f: &mut fmt::Formatter<'_>, stage: Stage, source: &'a Expr) -> fmt::Result {
        write!(f, "{}|>{}", self.inner(source), stage.as_str())
    }

    fn stage(
        self,
        f: &mut fmt::Formatter<'_>,
        source: &'a Expr,
        stage: &str,
        argument: &'a Expr,
    ) -> fmt::Result {
        write!(
            f,
            "{}|>{stage}({})",
            self.inner(source),
            self.inner(argument)
        )
    }

    fn quantified(
        self,
        f: &mut fmt::Formatter<'_>,
        quantifier: Quantifier,
        binder: &str,
        collection: &'a Expr,
        condition: &'a Expr,
    ) -> fmt::Result {
        write!(
            f,
            "({} {binder} in {}:{})",
            quantifier.as_str(),
            self.inner(collection),
            self.inner(condition)
        )
    }

    fn counted(self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Expr::Counted {
            counting,
            count,
            binder,
            collection,
            condition,
        } = self.expression
        else {
            return Ok(());
        };
        write!(f, "({} ", counting.as_str())?;
        if counting.is_percentage() {
            power_operand(f, self.inner(count), groups_count(count, ""))?;
            f.write_str(PERCENT)?;
        } else {
            power_operand(f, self.inner(count), groups_count(count, binder))?;
        }
        write!(
            f,
            " {binder} in {}:{})",
            self.inner(collection),
            self.inner(condition)
        )
    }

    fn conditional(self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Expr::Conditional {
            condition,
            consequent,
            alternate,
        } = self.expression
        else {
            return Ok(());
        };
        match self.mode {
            Mode::Position(items) if branch_words(self.expression) => write!(
                f,
                "{}?{}:{}",
                Shown {
                    expression: condition,
                    mode: Mode::Region(items),
                },
                Shown {
                    expression: consequent,
                    mode: self.mode,
                },
                Shown {
                    expression: alternate,
                    mode: self.mode,
                }
            ),
            Mode::Plain | Mode::Region(_) | Mode::Position(_) => write!(
                f,
                "({}?{}:{})",
                self.inner(condition),
                self.inner(consequent),
                self.inner(alternate)
            ),
        }
    }
}

impl fmt::Display for Shown<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.expression {
            Expr::Null => f.write_str("null"),
            Expr::Bool(bool) => write!(f, "{bool}"),
            Expr::Number(number) => f.write_str(&crate::value::format_number(*number)),
            Expr::String(string) => write!(f, "\"{string}\""),
            Expr::Template(parts) => write_template(f, parts),
            Expr::Interpolated(parts) => write_interpolated(f, parts),
            Expr::Regex(pattern) => write!(f, "/{pattern}/"),
            Expr::Identifier(name) => self.name(f, name),
            Expr::ClassRef(name) => write!(f, "${name}"),
            Expr::ObjectRef(id) => f.write_str(id),
            Expr::This => f.write_str("this"),
            Expr::Super(arguments) => self.super_call(f, arguments),
            Expr::Member { .. } | Expr::Pick { .. } => self.member(f),
            Expr::Transitive { .. } | Expr::TransitiveGroup { .. } => self.transitive(f),
            Expr::Version { .. } => self.version(f),
            Expr::Index { object, index } => self.index(f, object, index),
            Expr::Slice { .. } | Expr::SteppedSlice { .. } => self.slice(f),
            Expr::Subscript { object, axes } => self.subscript(f, object, axes),
            Expr::Call { callee, arguments } => self.call(f, callee, arguments),
            Expr::Unary { operator, operand } => write_unary(f, *operator, self.inner(operand)),
            Expr::Binary {
                operator,
                left,
                right,
            } => self.binary(f, *operator, left, right),
            Expr::Logical {
                operator,
                left,
                right,
            } => self.logical(f, *operator, left, right),
            // Both spellings render as one grouped symbol form. The grouping
            // keeps a conditional operand distinct from its enclosing operator
            // in graph keys, as `(c?a:b)+1` and `(c?a:b+1)` are different.
            Expr::Conditional { .. } => self.conditional(f),
            Expr::ConditionalMember { .. } => self.conditional_member(f),
            Expr::List(items) => self.list(f, items),
            Expr::ObjectLiteral(entries) => write_object_literal(f, *self, entries),
            Expr::SpreadObject(entries) => write_spread_object(f, *self, entries),
            Expr::Function(_) | Expr::Destructured { .. } => write_callable(f, self.expression),
            Expr::Assign { target, value } => write!(f, "{target}={value}"),
            Expr::Delete(operand) => self.delete(f, operand),
            Expr::Throw(exception) => write!(f, "throw {}", self.inner(exception)),
            Expr::Reason { .. }
            | Expr::Depth { .. }
            | Expr::Path { .. }
            | Expr::Combine { .. }
            | Expr::Union { .. }
            | Expr::Xor { .. } => self.link(f),
            Expr::Model => f.write_str("model"),
            Expr::Quantified {
                quantifier,
                binder,
                collection,
                condition,
            } => self.quantified(f, *quantifier, binder, collection, condition),
            Expr::Counted { .. } => self.counted(f),
            Expr::Plural { groups, condition } => self.plural(f, groups, condition),
            Expr::Consecutive { .. } => self.consecutive(f),
            Expr::Elements { element, clauses } => self.elements(f, element, clauses),
            Expr::Of { noun, operand } => write_of(f, noun.as_str(), self.inner(operand)),
            Expr::Enum(members) => write!(f, "enum{{{}}}", join(members)),
        }
    }
}

fn groups_count(count: &Expr, next: &str) -> bool {
    match count {
        Expr::Identifier(name) => {
            matches!(name.as_str(), "is" | "lambda" | "exactly")
                || (!next.is_empty()
                    && (matches!(name.as_str(), "all" | "any" | "every")
                        || Stage::from_name(name).is_some()))
                || (name == "at" && matches!(next, "least" | "most"))
        }
        Expr::Unary {
            operator: UnaryOp::Positional,
            ..
        } => false,
        Expr::Unary { operand, .. } => groups_count(operand, next),
        Expr::Of { operand, .. } => !groups_power_exponent(operand) && groups_count(operand, next),
        Expr::Member { object, .. }
        | Expr::Pick { object, .. }
        | Expr::Index { object, .. }
        | Expr::Slice { object, .. }
        | Expr::SteppedSlice { object, .. }
        | Expr::Subscript { object, .. }
        | Expr::Version {
            reference: object, ..
        }
        | Expr::Call { callee: object, .. } => groups_count(object, ""),
        Expr::Binary {
            operator: BinaryOp::Power,
            ..
        }
        | Expr::Delete(_)
        | Expr::ObjectLiteral(_)
        | Expr::SpreadObject(_)
        | Expr::Regex(_)
        | Expr::Super(_)
        | Expr::Enum(_)
        | Expr::Model
        | Expr::Function(_) => true,
        _ => groups_power_exponent(count),
    }
}

/// A postfix chain's base or a whole template interpolation. A
/// `NOUN of OPERAND` query is grouped there: its operand would otherwise take
/// the chain, as in `(mode of words).length`, and an interpolation reads only
/// a leading noun. Every other expression renders as before.
pub(super) struct Grouped<'a>(pub(super) Shown<'a>);

impl fmt::Display for Grouped<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0.expression {
            Expr::Of { .. } => write!(f, "({})", self.0),
            _ => write!(f, "{}", self.0),
        }
    }
}

struct Base<'a>(Shown<'a>);

impl fmt::Display for Base<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0.expression {
            Expr::Binary {
                operator: BinaryOp::Range | BinaryOp::RangeInclusive,
                ..
            }
            | Expr::Transitive { .. }
            | Expr::TransitiveGroup { .. } => write!(f, "({})", self.0),
            _ => write!(f, "{}", Grouped(self.0)),
        }
    }
}
