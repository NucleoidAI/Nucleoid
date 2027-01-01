use super::argument_rows::ArgumentList;
use super::elements::Elements;
use super::{ArgumentContext, MAX_CHAIN, Parser};
use crate::error::{Error, Position, Result};
use crate::lang::ast::lexer::{EXPECTED_VERSION_SELECTOR, Token};
use crate::lang::ast::{Expr, Function, UnaryOp, VersionSelector};

pub(super) fn expected_property(found: &Token) -> String {
    format!("Expected a property but found {}", found.describe())
}

impl Parser {
    pub(super) fn postfix(&mut self) -> Result<Expr> {
        let operand = self.operand.take();
        let chain = usize::from(operand.is_none() && self.reads_receiver());
        let expression = match operand {
            Some(operand) => operand,
            None => self.primary()?,
        };
        self.postfix_from(expression, chain)
    }

    pub(super) fn postfix_from(&mut self, mut expression: Expr, mut chain: usize) -> Result<Expr> {
        loop {
            chain += 1;

            if chain > MAX_CHAIN {
                return Err(self.error("Expression has too many parts"));
            }

            match self.peek() {
                Token::At => {
                    self.advance();
                    expression = Expr::Version {
                        reference: Box::new(expression),
                        selector: self.version_selector()?,
                    };
                }
                Token::Dot if self.range_operator().is_some() => break,
                Token::Dot => {
                    self.advance();
                    expression = self.member_or_pick(expression)?;
                }
                Token::LeftBracket => {
                    expression = self.subscript(expression, &mut chain)?;
                }
                Token::LeftParen => {
                    self.advance();
                    // Only direct names can construct classes. Even a
                    // reserved helper name may name a class on the existing
                    // assignment-instantiation route; actual call routing
                    // decides whether a bare assignment is a label.
                    let context = if matches!(&expression, Expr::Identifier(_)) {
                        ArgumentContext::PotentialConstructor
                    } else {
                        ArgumentContext::Ordinary
                    };
                    expression = self.call(expression, context)?;
                }
                _ => break,
            }
        }

        Ok(expression)
    }

    fn version_selector(&mut self) -> Result<VersionSelector> {
        let selector = match self.peek() {
            Token::VersionIndex(index) => Some(VersionSelector::Index(*index)),
            Token::Identifier(name) => VersionSelector::from_name(name),
            _ => None,
        };
        let Some(selector) = selector else {
            return Err(self.error(EXPECTED_VERSION_SELECTOR));
        };
        self.advance();
        Ok(selector)
    }

    pub(super) fn member_property(&mut self) -> Result<String> {
        match self.advance() {
            Token::Identifier(name) => Ok(name),
            Token::Keyword(keyword) => Ok(keyword.as_str().to_string()),
            other => Err(self.error(expected_property(&other))),
        }
    }

    fn call(&mut self, callee: Expr, context: ArgumentContext) -> Result<Expr> {
        if self.reads_argument_rows(&callee) {
            return self.unreserved(|parser| parser.argument_rows(&callee, context));
        }
        let elements = self.element_reading(&callee);
        let arguments = self.unreserved(|parser| parser.argument_list(context, elements))?;
        Ok(Expr::Call {
            callee: Box::new(callee),
            arguments,
        })
    }

    pub(super) fn arguments(&mut self, context: ArgumentContext) -> Result<Vec<Expr>> {
        self.unreserved(|parser| parser.argument_list(context, Elements::Accepted))
    }

    fn argument_list(&mut self, context: ArgumentContext, elements: Elements) -> Result<Vec<Expr>> {
        let mut arguments = Vec::new();

        while !self.check(&Token::RightParen) {
            let start = self.position;
            let named = self.starts_named_argument();
            let leads = elements == Elements::Read && arguments.is_empty();
            let argument = if leads {
                self.leading_argument(context)?
            } else {
                self.call_argument(context, ArgumentList::Call)?
            };
            if leads && self.starts_clauses(start, &argument) {
                arguments.push(self.elements(argument)?);
                break;
            }
            arguments.push(argument);

            let separated =
                self.eat(&Token::Comma) || (named && self.continues_named_arguments(context));
            if !separated {
                break;
            }
        }

        self.expect(&Token::RightParen)?;
        Ok(arguments)
    }

    pub(super) fn call_argument(
        &mut self,
        context: ArgumentContext,
        list: ArgumentList,
    ) -> Result<Expr> {
        let length = self.selector_length();
        if self.starts_selector(length, list) {
            self.nested_expression(|parser| parser.selector(length, list))
        } else if self.starts_subscript_selector(list) {
            self.nested_expression(|parser| parser.subscript_selector(list))
        } else if self.starts_section() {
            self.within(true, Self::section)
        } else {
            self.within(true, |parser| parser.argument(context))
        }
    }

    pub(super) fn starts_named_argument(&self) -> bool {
        matches!(self.peek(), Token::Identifier(_)) && self.peek_at(1) == &Token::Assign
    }

    pub(super) fn continues_named_arguments(&self, context: ArgumentContext) -> bool {
        matches!(context, ArgumentContext::PotentialConstructor) && self.starts_named_argument()
    }

    fn selector_length(&self) -> usize {
        let mut length = 0;
        while length < MAX_CHAIN
            && self.peek_at(2 * length) == &Token::Dot
            && matches!(
                self.peek_at(2 * length + 1),
                Token::Identifier(_) | Token::Keyword(_)
            )
        {
            length += 1;
        }
        length
    }

    pub(super) fn starts_selector(&self, length: usize, list: ArgumentList) -> bool {
        length == MAX_CHAIN || (length > 0 && list.ends_argument(self.peek_at(2 * length)))
    }

    fn selector(&mut self, length: usize, list: ArgumentList) -> Result<Expr> {
        if length == MAX_CHAIN {
            return Err(Error::syntax("Expression has too many parts")
                .at(self.position_at(2 * (MAX_CHAIN - 1))));
        }
        let mut path = Vec::with_capacity(length);
        for _ in 0..length {
            self.advance();
            path.push(self.member_property()?);
        }
        debug_assert!(list.ends_argument(self.peek()));
        Ok(Expr::Function(Function::selector(path)))
    }

    fn position_at(&self, offset: usize) -> Position {
        self.tokens
            .get(self.position + offset)
            .map_or_else(|| self.here(), |spanned| spanned.position)
    }

    pub(super) fn argument(&mut self, context: ArgumentContext) -> Result<Expr> {
        if self.starts_item_label(context) {
            return self.item_label();
        }
        let bare_label = self.starts_named_argument();
        let argument = self.without_head_read(Self::expression)?;
        // Grouping is normally erased by primary(). Preserve it only when
        // erasing it could turn an explicit assignment into a constructor
        // label. Compound assignments need the same escape. All other
        // arguments, including member calls, keep their existing AST shape.
        if matches!(context, ArgumentContext::PotentialConstructor)
            && !bare_label
            && matches!(&argument, Expr::Assign { target, .. }
                if matches!(target.as_ref(), Expr::Identifier(_)))
        {
            Ok(Expr::Unary {
                operator: UnaryOp::Positional,
                operand: Box::new(argument),
            })
        } else {
            Ok(argument)
        }
    }
}
