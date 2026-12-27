use super::is_assignment::Items;
use super::return_values::ends_return;
use super::{ArgumentContext, MAX_NESTING, Parser, Program, STATEMENTS_TOO_DEEP, SupposePremise};
use crate::error::Result;
use crate::lang::ast::lexer::{Keyword, Token};
use crate::lang::ast::{Expr, Stmt};

fn simple_statement(expression: Expr) -> Stmt {
    match expression {
        Expr::Assign { target, value } => Stmt::Assign {
            target: *target,
            value: *value,
        },
        other => Stmt::Expression(other),
    }
}

fn names_suppose(expression: &Expr) -> bool {
    matches!(expression, Expr::Identifier(name) if name == "suppose")
}

pub(super) fn heads_suppose(expression: &Expr) -> bool {
    match expression {
        Expr::Assign { value, .. } => names_suppose(value),
        _ => names_suppose(expression),
    }
}

impl Parser {
    pub(super) fn program(&mut self) -> Result<Program> {
        let mut statements = Vec::new();
        let mut positions = Vec::new();

        loop {
            self.skip_separators();

            if self.check(&Token::Eof) {
                break;
            }

            let position = self.here();
            self.statement(&mut statements)?;
            positions.resize(statements.len(), position);
        }

        Ok(Program {
            statements,
            positions,
        })
    }

    /// Parses the body introduced by a `:`, accepting both an indented block and
    /// a single statement written on the same line.
    pub(super) fn suite(&mut self) -> Result<Vec<Stmt>> {
        self.expect(&Token::Colon)?;
        self.suite_body()
    }

    /// Shares the existing body parser with conditional, exception and implicit
    /// iterator suites already qualified for colon omission by real indentation.
    pub(super) fn suite_body(&mut self) -> Result<Vec<Stmt>> {
        if self.eat(&Token::Newline) || self.check(&Token::Indent) {
            self.skip_newlines();
            self.expect(&Token::Indent)?;

            let mut statements = Vec::new();

            loop {
                self.skip_newlines();

                if self.check(&Token::Dedent) || self.check(&Token::Eof) {
                    break;
                }

                self.statement(&mut statements)?;
            }

            self.eat(&Token::Dedent);
            Ok(statements)
        } else {
            let mut statements = Vec::new();
            self.statement(&mut statements)?;

            while self.eat(&Token::Semicolon) {
                if matches!(self.peek(), Token::Newline | Token::Eof) {
                    break;
                }
                self.statement(&mut statements)?;
            }

            Ok(statements)
        }
    }

    /// Parses the statements of a `{ ... }` block.
    pub(super) fn braced(&mut self) -> Result<Vec<Stmt>> {
        self.expect(&Token::LeftBrace)?;

        let mut statements = Vec::new();

        loop {
            self.skip_separators();

            if self.eat(&Token::RightBrace) {
                break;
            }

            if self.check(&Token::Eof) {
                return Err(self.error("Unterminated block"));
            }

            self.statement(&mut statements)?;
        }

        Ok(statements)
    }

    pub(super) fn statement(&mut self, statements: &mut Vec<Stmt>) -> Result<()> {
        debug_assert_eq!(self.items, Items::Plain);
        self.depth += 1;

        if self.depth > MAX_NESTING || self.origin.exceeds(self.depth) {
            self.depth -= 1;
            return Err(self.error(STATEMENTS_TOO_DEEP));
        }

        let depth = self.depth;
        self.enter_statement(statements);
        let result = self.unreserved(|parser| {
            parser.within(false, |parser| {
                match parser.destructuring()? {
                    Some(declarations) => statements.extend(declarations),
                    None => statements.push(parser.statement_inner()?),
                }
                Ok(())
            })
        });
        self.leave_statement(statements);
        debug_assert_eq!(self.depth, depth);
        self.depth -= 1;
        result
    }

    pub(super) fn starts_statement(&self) -> bool {
        self.position
            .checked_sub(1)
            .and_then(|previous| self.tokens.get(previous))
            .is_none_or(|previous| {
                matches!(
                    previous.token,
                    Token::Newline
                        | Token::Semicolon
                        | Token::Indent
                        | Token::Dedent
                        | Token::LeftBrace
                        | Token::Colon
                        | Token::Then
                        | Token::Keyword(Keyword::Else)
                )
            })
    }

    fn statement_inner(&mut self) -> Result<Stmt> {
        if self.opens_suite("defer") {
            self.advance();
            return self.suite().map(Stmt::Defer);
        }

        if self.starts_together() {
            return self.together_statement();
        }

        if let Some(condition) = self.while_condition() {
            let body = self.suite()?;
            return Ok(Stmt::While { condition, body });
        }

        if self.starts_repeat_until() {
            return self.repeat_until_statement();
        }

        let start = self.position;
        if let Some(count) = self.repeat_count() {
            self.reserve_count(start)?;
            let body = self.suite()?;
            return Ok(Stmt::Repeat { count, body });
        }

        if let Some(statement) = self.indexed_statement()? {
            return Ok(statement);
        }
        self.check_loop_header()?;

        if let Some(name) = self.enum_header() {
            return self.enum_declaration(name);
        }

        match self.peek().clone() {
            Token::Keyword(Keyword::If) => self.if_statement(),
            Token::Keyword(Keyword::For) => self.for_statement(),
            Token::Keyword(Keyword::Class) => self.class_statement(),
            _ if self.starts_function_declaration() => self.function_statement(),
            Token::Keyword(Keyword::Try) => self.try_statement(),
            Token::Keyword(Keyword::Pass) => {
                self.advance();
                Ok(Stmt::Pass)
            }
            Token::Keyword(Keyword::Return) => self.return_statement(),
            Token::Keyword(Keyword::Throw) => self.throw_statement(),
            Token::Keyword(Keyword::Delete) => {
                self.advance();
                Ok(Stmt::Delete(self.expression()?))
            }
            Token::LeftBrace => Ok(Stmt::Block(self.braced()?)),
            Token::Identifier(name) if self.is_type_declaration() => {
                let type_name = self.declared_type()?;
                Ok(Stmt::Declaration { name, type_name })
            }
            Token::Identifier(_) if self.is_assertion_statement_at(0) => {
                self.advance();
                self.advance();
                // An ordinary call has an outer expression level in addition
                // to each argument's level. Preserve that same nesting budget.
                self.nested_expression(Self::assertion_expression)
                    .map(Stmt::Expression)
            }
            _ => self.expression_statement(),
        }
    }

    fn expression_statement(&mut self) -> Result<Stmt> {
        if let Some(statement) = self.search_statement()? {
            return Ok(statement);
        }
        if let Some(class) = self.implicit_class() {
            return self.implicit_statement(class);
        }
        let start = self.position;
        let outer = self.guarded_assignment_depth.replace(self.depth + 1);
        let expression = self.without_head_read(Self::expression);
        self.guarded_assignment_depth = outer;
        let expression = expression?;

        if self.starts_is_assignment(&expression) {
            return self.is_assignment(expression);
        }

        if self.starts_predicate(&expression) {
            return self.predicate(&expression);
        }

        self.expression_tail(start, expression)
    }

    pub(super) fn expression_tail(&mut self, start: usize, expression: Expr) -> Result<Stmt> {
        self.check_value_target(start, &expression)?;
        if self.starts_truthy_assignment() {
            self.check_path_target(&expression, "Invalid value assignment target")?;
            self.advance();
            self.advance();
            let value = self.receiving(&expression, Self::expression)?;
            return Ok(Stmt::TruthyValueAssign {
                target: expression,
                value,
            });
        }

        if self.starts_nullish_assignment() {
            self.check_path_target(&expression, "Invalid value assignment target")?;
            self.advance();
            self.advance();
            let value = self.receiving(&expression, Self::expression)?;
            return Ok(Stmt::NullishValueAssign {
                target: expression,
                value,
            });
        }

        if self.check(&Token::ColonAssign) {
            return self.value_assignment(expression);
        }

        if let Some(statement) = self.suppose_statement(&expression)? {
            return Ok(statement);
        }

        Ok(simple_statement(expression))
    }

    pub(super) fn starts_nullish_assignment(&self) -> bool {
        self.check(&Token::QuestionQuestion) && self.peek_at(1) == &Token::ColonAssign
    }

    pub(super) fn starts_truthy_assignment(&self) -> bool {
        self.check(&Token::AndAnd) && self.peek_at(1) == &Token::ColonAssign
    }

    fn return_statement(&mut self) -> Result<Stmt> {
        self.advance();

        if ends_return(self.peek()) {
            Ok(Stmt::Return(None))
        } else {
            Ok(Stmt::Return(Some(self.return_value()?)))
        }
    }

    fn value_assignment(&mut self, target: Expr) -> Result<Stmt> {
        self.check_path_target(&target, "Invalid value assignment target")?;
        self.advance();
        let value = self.receiving(&target, Self::expression)?;
        Ok(Stmt::ValueAssign { target, value })
    }

    fn suppose_statement(&mut self, expression: &Expr) -> Result<Option<Stmt>> {
        if !heads_suppose(expression) {
            return Ok(None);
        }
        let target = match expression {
            Expr::Assign { target, .. } => Some(target.as_ref().clone()),
            _ => None,
        };

        let mut body = Vec::new();
        if !self.check(&Token::Colon) {
            let Some(premise) = self.suppose_premise() else {
                return Ok(None);
            };
            body.push(premise);
        }
        body.extend(self.suite()?);

        Ok(Some(Stmt::Suppose { target, body }))
    }

    pub(super) fn suppose_premise(&mut self) -> Option<Stmt> {
        if self.starts_colon_statement_at(0)
            || matches!(
                self.peek(),
                Token::Newline | Token::Semicolon | Token::Dedent | Token::RightBrace | Token::Eof
            )
        {
            return None;
        }

        let attempt = (self.position, self.depth);
        let outcome = if let Some(outcome) = self.suppose_premises.get(&attempt) {
            outcome.clone()
        } else {
            let outcome = self.attempt_suppose_premise();
            self.suppose_premises.insert(attempt, outcome.clone());
            outcome
        };
        let SupposePremise {
            premise,
            end,
            misplaced_every,
        } = outcome?;
        self.position = end;
        self.adopt(misplaced_every);
        Some(simple_statement(premise))
    }

    fn attempt_suppose_premise(&mut self) -> Option<SupposePremise> {
        let start = self.position;
        let (clause, misplaced_every) = self.tentatively(Self::clause_before_colon);
        let outcome = clause.map(|premise| SupposePremise {
            premise,
            end: self.position,
            misplaced_every,
        });
        self.position = start;
        let end = outcome.as_ref()?.end;
        if self.words
            && self.accepted(Self::attempt_suppose_premise).is_none()
            && self.separates(start, end)
        {
            return None;
        }
        outcome
    }

    pub(super) fn accepted<T>(&mut self, parse: impl FnOnce(&mut Self) -> T) -> T {
        let mut probe = Parser {
            position: self.position,
            depth: self.depth,
            context: self.context,
            lists: self.lists,
            enclosed: self.enclosed,
            in_class: self.in_class,
            handler: self.handler,
            dots: self.dots.probed(),
            receiver: self.receiver.clone(),
            class: self.class.clone(),
            targets: self.targets,
            if_statements: self.if_statements,
            ..self.rewound()
        };
        let parsed = parse(&mut probe);
        self.tokens = probe.tokens;
        self.line_starts = probe.line_starts;
        self.mustaches = probe.mustaches;
        self.memos = probe.memos;
        self.stage_readings = probe.stage_readings;
        self.thens = probe.thens;
        parsed
    }

    pub(super) fn separates(&mut self, from: usize, colon: usize) -> bool {
        self.accepted(|parser| {
            parser.position = from;
            parser.depth = parser.depth.saturating_sub(1);
            let mut statements = Vec::new();
            for _ in from..=colon {
                if parser.position > colon {
                    return true;
                }
                if parser.statement(&mut statements).is_err() {
                    return false;
                }
            }
            parser.position > colon
        })
    }

    pub(super) fn clause_before_colon(&mut self) -> Option<Expr> {
        let clause = self.clause_expression().ok()?;
        self.owns_colon().then_some(clause)
    }

    pub(super) fn owns_colon(&self) -> bool {
        self.check(&Token::Colon) && !self.ends_with_lambda_word()
    }

    fn ends_with_lambda_word(&self) -> bool {
        let token = |back: usize| {
            self.position
                .checked_sub(back)
                .and_then(|index| self.tokens.get(index))
                .map(|spanned| &spanned.token)
        };
        matches!(token(1), Some(Token::Identifier(name)) if name == "lambda")
            && token(2) != Some(&Token::At)
    }

    fn assertion_expression(&mut self) -> Result<Expr> {
        // Keep the same argument AST as parenthesized assert(...).
        // Evaluation is still the ordinary helper, not a constructor.
        let actual = self.within(true, |parser| {
            parser.argument(ArgumentContext::PotentialConstructor)
        })?;
        self.expect(&Token::Comma)?;
        let expected = self.argument(ArgumentContext::PotentialConstructor)?;
        if self.check(&Token::Comma) {
            return Err(self.error("Assertion statements expect exactly two arguments"));
        }
        Ok(Expr::Call {
            callee: Box::new(Expr::Identifier("assert".to_string())),
            arguments: vec![actual, expected],
        })
    }

    /// Distinguishes `a: int` (a declaration) from a labelled suite.
    pub(super) fn is_type_declaration(&self) -> bool {
        self.is_type_declaration_at(0)
    }

    /// Whether a complete `name: Type` declaration, which is also a class
    /// field, starts at `offset`: a name, its colon and one type name before
    /// a statement boundary.
    pub(super) fn is_type_declaration_at(&self, offset: usize) -> bool {
        matches!(self.peek_at(offset), Token::Identifier(_))
            && self.peek_at(offset + 1) == &Token::Colon
            && matches!(self.peek_at(offset + 2), Token::Identifier(_))
            && matches!(
                self.peek_at(offset + 3),
                Token::Newline | Token::Semicolon | Token::Dedent | Token::Eof
            )
    }

    /// Whether NUC 45's `assert: actual, expected` statement starts at
    /// `offset`.
    fn is_assertion_statement_at(&self, offset: usize) -> bool {
        matches!(self.peek_at(offset), Token::Identifier(name) if name == "assert")
            && self.peek_at(offset + 1) == &Token::Colon
    }

    /// Whether a statement led by a name and its colon starts at `offset`:
    /// exactly the declaration or assertion guard that the statement parser
    /// itself uses. These are the only statements a name and a colon begin,
    /// and statement loops accept them directly after an expression
    /// statement.
    pub(super) fn starts_colon_statement_at(&self, offset: usize) -> bool {
        self.is_type_declaration_at(offset) || self.is_assertion_statement_at(offset)
    }
}
