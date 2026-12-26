use super::braces::MemberAssignments;
use super::is_assignment::Branches;
use super::{
    CompoundOp, EXPRESSIONS_TOO_DEEP, ExpressionContext, MAX_CHAIN, MAX_NESTING, Parser,
    PythonCondition,
};
use crate::error::{Error, Result};
use crate::lang::ast::lexer::{Keyword, Token};
use crate::lang::ast::{BinaryOp, Expr, LogicalOp, SetOperation};
use crate::reasoning::Stage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PathTarget {
    Plain,
    TooManyParts,
    Invalid,
}

impl PathTarget {
    pub(super) fn of(mut target: &Expr) -> Self {
        let mut parts = 0;
        while let Expr::Member { object, .. }
        | Expr::Version {
            reference: object, ..
        } = target
        {
            parts += 1;
            if parts > MAX_CHAIN {
                return PathTarget::TooManyParts;
            }
            target = object;
        }

        match target {
            Expr::Identifier(_) => PathTarget::Plain,
            Expr::ClassRef(_) | Expr::This if parts > 0 => PathTarget::Plain,
            _ => PathTarget::Invalid,
        }
    }
}

impl CompoundOp {
    fn lowered(self, target: &Expr, value: Expr) -> Expr {
        match self {
            CompoundOp::Arithmetic(operator) => Expr::Binary {
                operator,
                left: Box::new(target.clone()),
                right: Box::new(value),
            },
            CompoundOp::Logical(operator) => Expr::Logical {
                operator,
                left: Box::new(target.clone()),
                right: Box::new(value),
            },
            CompoundOp::Member => value,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum StageReading {
    #[default]
    Absent,
    Encountered,
    Read,
}

impl StageReading {
    fn encounter(&mut self, stage: Stage) -> Option<Stage> {
        if *self == Self::Read {
            return Some(stage);
        }
        *self = Self::Encountered;
        None
    }
}

impl Parser {
    pub(super) fn expression(&mut self) -> Result<Expr> {
        self.expression_in(ExpressionContext::Ordinary)
    }

    /// An `if`/`else`/`for` header, subscript start or conditional consequent:
    /// its top-level `:` belongs to the enclosing construct, never to a
    /// contextual `lambda`.
    pub(super) fn clause_expression(&mut self) -> Result<Expr> {
        self.clause(|clause| clause.assignment_expression(Branches::Plain))
    }

    fn consequent(&mut self, branches: Branches) -> Result<Expr> {
        self.clause(|clause| {
            clause.thrown_or(ExpressionContext::Clause, |branch| {
                branch.assignment_expression(branches)
            })
        })
    }

    pub(super) fn clause(&mut self, parse: impl FnOnce(&mut Self) -> Result<Expr>) -> Result<Expr> {
        self.within(true, |parser| {
            parser.nested_expression_in(ExpressionContext::Clause, parse)
        })
    }

    pub(super) fn expression_in(&mut self, context: ExpressionContext) -> Result<Expr> {
        self.nested_expression_in(context, Self::expression_inner)
    }

    /// Runs one nested `parse` in `context`, then restores the enclosing
    /// context whether or not it succeeded.
    pub(super) fn nested_expression_in(
        &mut self,
        context: ExpressionContext,
        parse: impl FnOnce(&mut Self) -> Result<Expr>,
    ) -> Result<Expr> {
        let outer = std::mem::replace(&mut self.context, context);
        let expression = self.nested_expression(parse);
        self.context = outer;
        expression
    }

    pub(super) fn nested_expression(
        &mut self,
        parse: impl FnOnce(&mut Self) -> Result<Expr>,
    ) -> Result<Expr> {
        self.depth += 1;

        if self.depth > MAX_NESTING || self.origin.exceeds(self.depth) {
            self.depth -= 1;
            return Err(self.error(EXPRESSIONS_TOO_DEEP));
        }

        let depth = self.depth;
        let result = parse(self);
        debug_assert_eq!(self.depth, depth);
        self.depth -= 1;
        result
    }

    fn expression_inner(&mut self) -> Result<Expr> {
        self.assignment_expression(Branches::Plain)
    }

    pub(super) fn assignment_expression(&mut self, branches: Branches) -> Result<Expr> {
        let start = self.position;
        let left = self.conditional_with(branches)?;
        self.assignment(start, branches, left)
    }

    fn assignment(&mut self, start: usize, branches: Branches, left: Expr) -> Result<Expr> {
        let operator = match self.peek() {
            Token::Assign => None,
            Token::PlusAssign => Some(CompoundOp::Arithmetic(BinaryOp::Add)),
            Token::MinusAssign => Some(CompoundOp::Arithmetic(BinaryOp::Subtract)),
            Token::StarAssign => Some(CompoundOp::Arithmetic(BinaryOp::Multiply)),
            Token::StarStarAssign => Some(CompoundOp::Arithmetic(BinaryOp::Power)),
            Token::SlashAssign => Some(CompoundOp::Arithmetic(BinaryOp::Divide)),
            Token::PercentAssign => Some(CompoundOp::Arithmetic(BinaryOp::Modulo)),
            Token::AndAndAssign => Some(CompoundOp::Logical(LogicalOp::And)),
            Token::OrOrAssign => Some(CompoundOp::Logical(LogicalOp::Or)),
            Token::DotAssign if self.origin.member_assignments == MemberAssignments::Read => {
                Some(CompoundOp::Member)
            }
            _ => return Ok(left),
        };
        self.check_target_start(start)?;
        self.check_member_target(start, &left)?;
        if let Some(variable) = self.at_variable_since(start) {
            return self.reject_at_variable(variable);
        }
        let left = self.unmark(branches, left);

        if operator.is_some() {
            self.check_compound_target(&left)?;
        }

        let assigned = self.assigned(&left);
        self.advance();
        let items = self.leave_items();
        let value = self.receiving(&left, |parser| match operator {
            Some(CompoundOp::Member) => parser.member_value(&left),
            Some(CompoundOp::Arithmetic(_) | CompoundOp::Logical(_)) | None => {
                parser.assigned_value(assigned)
            }
        });
        self.items = items;
        let value = value?;
        let value = match operator {
            Some(operator) => operator.lowered(&left, value),
            None => value,
        };
        Ok(Expr::Assign {
            target: Box::new(left),
            value: Box::new(value),
        })
    }

    /// Only clone bounded, plain paths. A computed target containing another
    /// compound assignment could otherwise double its tree at each lowering.
    fn check_compound_target(&self, target: &Expr) -> Result<()> {
        self.check_path_target(target, "Invalid compound assignment target")
    }

    pub(super) fn check_path_target(&self, target: &Expr, invalid: &str) -> Result<()> {
        match PathTarget::of(target) {
            PathTarget::Plain => Ok(()),
            PathTarget::TooManyParts => Err(self.error("Expression has too many parts")),
            PathTarget::Invalid => Err(self.error(invalid)),
        }
    }

    /// `condition ? consequent : alternate` or Python's
    /// `consequent if condition else alternate`: one right-associative level
    /// above assignment and below the reasoning pipeline. Both spellings build
    /// the same node. The consequent after `?` is a full expression whose
    /// following `:` belongs to the conditional; the alternate continues in
    /// the enclosing context.
    pub(super) fn conditional(&mut self) -> Result<Expr> {
        self.conditional_with(Branches::Plain)
    }

    fn conditional_with(&mut self, branches: Branches) -> Result<Expr> {
        let start = self.position;
        let operand = self.pipeline()?;
        let operand = self.coalescing(operand)?;
        let end = self.position;

        let (condition, consequent) = if self.eat(&Token::Question) {
            let consequent = self.branch(branches, |parser| parser.consequent(branches))?;
            self.expect(&Token::Colon)?;
            (operand, consequent)
        } else if let Some(condition) = self.python_condition() {
            (condition, branches.mark(start, end, operand))
        } else {
            return Ok(operand);
        };

        let alternate = self.branch(branches, |parser| {
            parser.thrown_or(parser.context, |plain| {
                plain.nested_expression(|alternate| alternate.conditional_with(branches))
            })
        })?;
        Ok(Expr::Conditional {
            condition: Box::new(condition),
            consequent: Box::new(consequent),
            alternate: Box::new(alternate),
        })
    }

    fn branch(
        &mut self,
        branches: Branches,
        parse: impl FnOnce(&mut Self) -> Result<Expr>,
    ) -> Result<Expr> {
        let start = self.position;
        let branch = parse(self)?;
        Ok(branches.mark(start, self.position, branch))
    }

    /// Qualifies a Python-style conditional after a complete operand: `if`,
    /// one condition,
    /// and an immediately following `else`, which is consumed. Any other
    /// outcome consumes nothing, so the statement parser still reads `if` as
    /// an adjacent statement with its original positions and diagnostics.
    /// Template interpolations keep ignoring a trailing `if`.
    pub(super) fn python_condition(&mut self) -> Option<Expr> {
        if matches!(
            self.context,
            ExpressionContext::Interpolation | ExpressionContext::ComprehensionSource
        ) || self.peek() != &Token::Keyword(Keyword::If)
        {
            return None;
        }

        let attempt = (self.position, self.depth);
        let outcome = if let Some(outcome) = self.conditions().get(&attempt) {
            outcome.clone()
        } else {
            let outcome = self.attempt_python_condition();
            self.conditions().insert(attempt, outcome.clone());
            outcome
        };
        let PythonCondition {
            condition,
            end,
            misplaced_every,
        } = outcome?;
        self.position = end;
        self.adopt(misplaced_every);
        Some(condition)
    }

    /// Parses one Python-style condition after `if` without keeping any
    /// position, depth or context change.
    fn attempt_python_condition(&mut self) -> Option<PythonCondition> {
        let start = self.position;
        self.advance();
        let (condition, misplaced_every) = self.tentatively(|parser| {
            parser.within(true, |parser| {
                parser.nested_expression_in(ExpressionContext::Clause, Self::coalescing_expression)
            })
        });
        let outcome = match condition {
            Ok(condition) if self.eat_keyword(Keyword::Else) => Some(PythonCondition {
                condition,
                end: self.position,
                misplaced_every,
            }),
            _ => None,
        };
        self.position = start;
        outcome
    }

    pub(super) fn coalescing_expression(&mut self) -> Result<Expr> {
        let operand = self.pipeline()?;
        self.coalescing(operand)
    }

    fn coalescing(&mut self, first: Expr) -> Result<Expr> {
        let mut lefts = Vec::new();
        let mut last = first;

        while self.check(&Token::QuestionQuestion) {
            if self.guarded_assignment_depth == Some(self.depth) && self.starts_nullish_assignment()
            {
                break;
            }
            self.advance();
            if lefts.len() >= MAX_CHAIN {
                return Err(self.error("Expression has too many operands"));
            }

            let next = self.thrown_or(self.context, Self::pipeline)?;
            lefts.push(std::mem::replace(&mut last, next));
        }

        Ok(lefts
            .into_iter()
            .rev()
            .fold(last, |right, left| Expr::Logical {
                operator: LogicalOp::Coalesce,
                left: Box::new(left),
                right: Box::new(right),
            }))
    }

    fn pipeline(&mut self) -> Result<Expr> {
        let mut left = self.logical_or()?;

        let mut chain = 0;

        while self.check(&Token::Pipe) {
            self.advance();
            chain += 1;

            if chain > MAX_CHAIN {
                return Err(self.error("Expression has too many operands"));
            }

            lower_model(&mut left);
            left = self.stage(left)?;
        }

        Ok(left)
    }

    fn simple_stage(&mut self) -> Option<Stage> {
        let Token::Identifier(name) = self.peek() else {
            return None;
        };
        if name == Stage::Intermediates.as_str() {
            return self
                .stage_readings
                .intermediates
                .encounter(Stage::Intermediates);
        }
        if name == Stage::Junctions.as_str() {
            return self.stage_readings.junctions.encounter(Stage::Junctions);
        }
        if name == Stage::Frontier.as_str() {
            return self.stage_readings.frontier.encounter(Stage::Frontier);
        }
        for stage in [Stage::Nearest, Stage::Farthest] {
            if name == stage.as_str() {
                return self.stage_readings.distance_extremes.encounter(stage);
            }
        }
        pipeline_stage(name)
            .or_else(|| self.additional_stage.filter(|stage| stage.as_str() == name))
    }

    fn stage(&mut self, source: Expr) -> Result<Expr> {
        if let Some(stage) = self.simple_stage() {
            self.advance();
            return Ok(Expr::Reason {
                stage,
                source: Box::new(source),
            });
        }

        if let Token::Identifier(name) = self.peek() {
            if name == "depth" && self.peek_at(1) == &Token::LeftParen {
                return Ok(Expr::Depth {
                    source: Box::new(source),
                    limit: self.stage_argument()?,
                });
            }

            if name == "path" && self.peek_at(1) == &Token::LeftParen {
                return Ok(Expr::Path {
                    source: Box::new(source),
                    target: self.stage_argument()?,
                });
            }

            if let (Some(operation), Token::LeftParen) =
                (SetOperation::from_name(name), self.peek_at(1))
            {
                return Ok(Expr::Combine {
                    operation,
                    source: Box::new(source),
                    other: self.selection_argument()?,
                });
            }

            if name == "union" && self.peek_at(1) == &Token::LeftParen {
                return Ok(Expr::Union {
                    source: Box::new(source),
                    other: self.selection_argument()?,
                });
            }

            if name == "xor" && self.peek_at(1) == &Token::LeftParen {
                return Ok(Expr::Xor {
                    source: Box::new(source),
                    other: self.selection_argument()?,
                });
            }

            return Err(Error::type_error(format!("{name} is not an operation")));
        }

        Err(self.error("Expected an operation"))
    }

    fn stage_argument(&mut self) -> Result<Box<Expr>> {
        self.position += 2;
        let argument = self.unreserved(|parser| parser.within(true, Self::expression))?;
        self.expect(&Token::RightParen)?;
        Ok(Box::new(argument))
    }

    fn selection_argument(&mut self) -> Result<Box<Expr>> {
        let mut argument = self.stage_argument()?;
        lower_model(&mut argument);
        Ok(argument)
    }
}

fn pipeline_stage(name: &str) -> Option<Stage> {
    match name {
        "diff" => Some(Stage::Diff),
        "nodes" => Some(Stage::Nodes),
        "holds" => Some(Stage::Holds),
        "edges" => Some(Stage::Edges),
        "indegrees" => Some(Stage::Indegrees),
        "distances" => Some(Stage::Distances),
        "entries" => Some(Stage::Entries),
        "origins" => Some(Stage::Origins),
        "outcomes" => Some(Stage::Outcomes),
        other => Stage::from_name(other),
    }
}

fn lower_model(selection: &mut Expr) {
    if matches!(selection, Expr::Identifier(name) if name == "model") {
        *selection = Expr::Model;
    }
}
