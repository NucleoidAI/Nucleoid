use super::{ExpressionContext, MAX_CHAIN, Parser};
use crate::error::Result;
use crate::lang::ast::lexer::{Keyword, Token};
use crate::lang::ast::{BinaryOp, Expr, LogicalOp, Noun, UnaryOp};
use crate::reasoning::Stage;

impl Parser {
    pub(super) fn logical_or(&mut self) -> Result<Expr> {
        let mut left = self.logical_and()?;

        let mut chain = 0;

        while self.check(&Token::OrOr) || self.check(&Token::Keyword(Keyword::Or)) {
            self.advance();
            chain += 1;

            if chain > MAX_CHAIN {
                return Err(self.error("Expression has too many operands"));
            }

            let right = match self.abbreviated_subject(&left) {
                Some(subject) => self.with_operand(Some(subject), Self::logical_and),
                None => self.thrown_or(self.context, Self::logical_and),
            }?;
            left = Expr::Logical {
                operator: LogicalOp::Or,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn logical_and(&mut self) -> Result<Expr> {
        let mut left = self.equality()?;

        let mut chain = 0;

        while self.check(&Token::AndAnd) || self.check(&Token::Keyword(Keyword::And)) {
            if self.guarded_assignment_depth == Some(self.depth) && self.starts_truthy_assignment()
            {
                break;
            }
            self.advance();
            chain += 1;

            if chain > MAX_CHAIN {
                return Err(self.error("Expression has too many operands"));
            }

            let right = match self.abbreviated_subject(&left) {
                Some(subject) => self.with_operand(Some(subject), Self::equality),
                None => self.equality(),
            }?;
            left = Expr::Logical {
                operator: LogicalOp::And,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn equality(&mut self) -> Result<Expr> {
        let mut left = self.relational()?;

        let mut chain = 0;

        loop {
            let operator = match self.peek() {
                Token::Equal => BinaryOp::Equal,
                Token::NotEqual => BinaryOp::NotEqual,
                Token::StrictEqual => BinaryOp::StrictEqual,
                Token::StrictNotEqual => BinaryOp::StrictNotEqual,
                _ => match self.word_comparison() {
                    Some(operator) => operator,
                    None => break,
                },
            };

            self.advance();
            if operator == BinaryOp::IsNot {
                self.advance();
            }
            chain += 1;

            if chain > MAX_CHAIN {
                return Err(self.error("Expression has too many operands"));
            }

            let start = self.position;
            let right = match operator {
                BinaryOp::Is | BinaryOp::IsNot => self.compared(),
                _ => self.relational(),
            }?;
            let word = self.position == start + 1 && matches!(right, Expr::Identifier(_));
            self.record_comparison_end(operator);
            left = Expr::Binary {
                operator: match operator {
                    BinaryOp::Is if !word => BinaryOp::Equal,
                    BinaryOp::IsNot if !word => BinaryOp::NotEqual,
                    operator => operator,
                },
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn compared(&mut self) -> Result<Expr> {
        let items = self.enter_variables();
        let right = self.relational();
        self.items = items;
        right
    }

    fn relational(&mut self) -> Result<Expr> {
        let mut left = self.range()?;

        let mut chain = 0;

        loop {
            let operator = match self.peek() {
                Token::Less => BinaryOp::Less,
                Token::LessEqual => BinaryOp::LessEqual,
                Token::Greater => BinaryOp::Greater,
                Token::GreaterEqual => BinaryOp::GreaterEqual,
                _ => match self.membership() {
                    Some(operator) => operator,
                    None => break,
                },
            };

            let start = self.position;
            self.advance();
            if operator == BinaryOp::NotIn {
                self.advance();
            }
            chain += 1;

            if chain > MAX_CHAIN {
                return Err(self.error("Expression has too many operands"));
            }

            let right = self.range()?;
            if self.leaves_quantifier_colon(operator) {
                self.position = start;
                break;
            }
            self.record_comparison_end(operator);
            left = Expr::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn membership(&self) -> Option<BinaryOp> {
        if matches!(
            self.context,
            ExpressionContext::Interpolation | ExpressionContext::Standalone
        ) {
            return None;
        }

        match (self.peek(), self.peek_at(1)) {
            (Token::Keyword(Keyword::In), _) => Some(BinaryOp::In),
            (Token::Keyword(Keyword::Not), Token::Keyword(Keyword::In)) => Some(BinaryOp::NotIn),
            (Token::Bang, Token::Keyword(Keyword::In)) if self.touches_next() => {
                Some(BinaryOp::NotIn)
            }
            _ => None,
        }
    }

    fn touches_next(&self) -> bool {
        let Some([current, next]) = self.tokens.get(self.position..self.position + 2) else {
            return false;
        };
        next.position.line == current.position.line
            && next.position.column == current.position.column + 1
    }

    fn leaves_quantifier_colon(&self, operator: BinaryOp) -> bool {
        matches!(operator, BinaryOp::In | BinaryOp::NotIn)
            && self.context != ExpressionContext::Clause
            && self.check(&Token::Colon)
    }

    fn range(&mut self) -> Result<Expr> {
        let start = self.additive()?;
        let Some(operator) = self.range_operator() else {
            return Ok(start);
        };
        self.position += 3;
        let end = self.additive()?;
        if self.range_operator().is_some() {
            return Err(self.error(format!("Unexpected {}", self.peek().describe())));
        }
        Ok(Expr::Binary {
            operator,
            left: Box::new(start),
            right: Box::new(end),
        })
    }

    fn additive(&mut self) -> Result<Expr> {
        let mut left = self.multiplicative()?;

        let mut chain = 0;

        loop {
            let operator = match self.peek() {
                Token::Plus => BinaryOp::Add,
                Token::Minus => BinaryOp::Subtract,
                _ => break,
            };

            self.advance();
            chain += 1;

            if chain > MAX_CHAIN {
                return Err(self.error("Expression has too many operands"));
            }

            let right = self.multiplicative()?;
            left = Expr::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn multiplicative(&mut self) -> Result<Expr> {
        let mut left = self.unary()?;

        let mut chain = 0;

        loop {
            let operator = match self.peek() {
                Token::Star => BinaryOp::Multiply,
                Token::Slash => BinaryOp::Divide,
                Token::Percent => BinaryOp::Modulo,
                _ => break,
            };

            self.advance();
            chain += 1;

            if chain > MAX_CHAIN {
                return Err(self.error("Expression has too many operands"));
            }

            let right = self.unary()?;
            left = Expr::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    pub(super) fn unary(&mut self) -> Result<Expr> {
        if self.operand.is_some() {
            return self.exponent();
        }
        if let Token::Identifier(name) = self.peek() {
            if let Some(stage) = Stage::from_name(name) {
                // An ordinary object value wins before the next explicit
                // field, even on the right of an operator or an arrow.
                let field_boundary = self.context == ExpressionContext::ObjectValue
                    && matches!(stage, Stage::Stated | Stage::Derived)
                    && matches!(self.peek_at(1), Token::Identifier(_))
                    && self.peek_at(2) == &Token::Colon;
                if self.starts_operand(1) && !field_boundary {
                    self.advance();
                    let operand = self.nested_expression(Self::unary)?;

                    return Ok(Expr::Reason {
                        stage,
                        source: Box::new(operand),
                    });
                }
            }
        }

        if let Some(noun) = self.noun_query() {
            self.position += 2;
            let operand = self.nested_expression(Self::unary)?;

            return Ok(Expr::Of {
                noun,
                operand: Box::new(operand),
            });
        }

        let operator = match self.peek() {
            Token::Bang | Token::Keyword(Keyword::Not) => UnaryOp::Not,
            Token::Minus => UnaryOp::Negate,
            Token::Plus => UnaryOp::Plus,
            Token::Keyword(Keyword::TypeOf) => UnaryOp::TypeOf,
            _ => return self.exponent(),
        };

        self.advance();
        let operand = self.nested_expression(Self::unary)?;

        Ok(Expr::Unary {
            operator,
            operand: Box::new(operand),
        })
    }

    fn exponent(&mut self) -> Result<Expr> {
        let base = self.postfix()?;
        if !self.eat(&Token::StarStar) {
            return Ok(base);
        }
        let exponent = self.nested_expression(Self::unary)?;
        Ok(Expr::Binary {
            operator: BinaryOp::Power,
            left: Box::new(base),
            right: Box::new(exponent),
        })
    }

    /// The noun of a `NOUN of OPERAND` query starting here (NUC 75): a
    /// noun-named list query, then `of`. Accepted syntax gives `of` no other
    /// place in an expression; a `for` header takes its loop name before any
    /// expression starts. A template interpolation keeps ignoring trailing
    /// tokens, so `${sum of xs}` still reads `sum`, as quantifiers and
    /// `lambda` stay names there.
    pub(super) fn noun_query(&self) -> Option<Noun> {
        if self.context == ExpressionContext::Interpolation
            || self.peek_at(1) != &Token::Keyword(Keyword::Of)
        {
            return None;
        }

        match self.peek() {
            Token::Identifier(name) => Noun::from_name(name),
            _ => None,
        }
    }

    fn starts_operand(&self, offset: usize) -> bool {
        matches!(
            self.peek_at(offset),
            Token::Identifier(_) | Token::ClassRef(_)
        )
    }
}
