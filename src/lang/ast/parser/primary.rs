use std::sync::Arc;

use super::members::{Literal, Written};
use super::{ArgumentContext, ExpressionContext, ParameterList, Parser};
use crate::error::Result;
use crate::lang::ast::lexer::{Keyword, Token, unescape};
use crate::lang::ast::{Expr, Function, FunctionBody, ObjectEntry, Quantifier};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ObjectValues {
    Colons,
    NumberLed,
}

fn object_expression(entries: Vec<ObjectEntry>) -> Expr {
    if entries
        .iter()
        .any(|entry| matches!(entry, ObjectEntry::Spread(_)))
    {
        return Expr::SpreadObject(entries);
    }
    Expr::ObjectLiteral(
        entries
            .into_iter()
            .filter_map(|entry| match entry {
                ObjectEntry::Property(key, value) => Some((key, value)),
                ObjectEntry::Spread(_) => None,
            })
            .collect(),
    )
}

impl Parser {
    pub(super) fn primary(&mut self) -> Result<Expr> {
        if self.check(&Token::At) {
            return self.at_variable();
        }
        if self.context != ExpressionContext::Interpolation {
            if let Some(quantified) = self.quantified_operand()? {
                return Ok(quantified);
            }
            if self.starts_spelled_class() {
                return self.spelled_class();
            }
        }
        // `name => ...` or `name -> ...`. Check before taking the name so
        // that ordinary identifier operands are not cloned here.
        if matches!(self.peek(), Token::Identifier(_)) && self.peek_at(1).is_arrow() {
            let parameter = self.untyped_parameter()?;
            self.advance();
            return self.arrow_body(ParameterList::plain(vec![parameter]));
        }
        if let Some(arrow) = self.pattern_arrow()? {
            return Ok(arrow);
        }

        // `lambda a, b: ...`
        if let Some(count) = self.lambda_parameter_count() {
            return self.lambda(count);
        }

        // `(a, b) => ...` or `(a, b) -> ...`
        if self.check(&Token::LeftParen) && self.is_arrow_parameters() {
            let list = self.parameters()?;
            self.expect_arrow()?;
            return self.arrow_body(list);
        }
        if let Some(operator) = self.operator_function() {
            return Ok(operator);
        }

        match self.advance() {
            Token::Dot if self.reads_behind() => self.receiver_read(),
            Token::Number(number) => Ok(Expr::Number(number)),
            Token::Str(string) => self.quoted_string(string),
            Token::StringTemplate(template) => self.string_template(&template),
            Token::FString(template) => self.f_string(&template),
            Token::Template(template) => self.template(&template),
            Token::Regex(pattern) => Ok(Expr::Regex(pattern)),
            Token::Identifier(name) => Ok(Expr::Identifier(name)),
            Token::ClassRef(name) => Ok(Expr::ClassRef(name)),
            Token::Keyword(Keyword::True) => Ok(Expr::Bool(true)),
            Token::Keyword(Keyword::False) => Ok(Expr::Bool(false)),
            Token::Keyword(Keyword::Null) => Ok(Expr::Null),
            Token::Keyword(Keyword::This) => Ok(Expr::This),
            Token::Keyword(Keyword::New) => self.nested_expression(Self::primary),
            Token::Keyword(Keyword::Delete) => {
                let operand = self.nested_expression(Self::unary)?;
                Ok(Expr::Delete(Box::new(operand)))
            }
            Token::Keyword(Keyword::Super) => self.super_call(),
            Token::Keyword(Keyword::Function) => self.function_literal(),
            Token::LeftParen => self.unreserved(|parser| {
                let expression = parser.within(true, Self::expression)?;
                parser.expect(&Token::RightParen)?;
                Ok(expression)
            }),
            Token::LeftBracket => self.unreserved(Self::list_literal),
            Token::LeftBrace => self.unreserved(Self::object_literal),
            other => Err(self.error(format!("Unexpected {}", other.describe()))),
        }
    }

    fn super_call(&mut self) -> Result<Expr> {
        // Only an immediate `(` introduces arguments, not separators.
        let arguments = if self.eat(&Token::LeftParen) {
            self.arguments(ArgumentContext::PotentialConstructor)?
        } else {
            Vec::new()
        };
        Ok(Expr::Super(arguments))
    }

    fn function_literal(&mut self) -> Result<Expr> {
        let list = self.parameters()?;
        let items = self.leave_items();
        let body = self.function_body(Self::braced);
        self.items = items;
        let body = body?;
        Ok(Expr::Function(Arc::new(Function::destructuring(
            None,
            list.parameters,
            list.patterns,
            FunctionBody::Block(body),
        ))))
    }

    fn object_literal(&mut self) -> Result<Expr> {
        let mut entries = Vec::new();

        loop {
            self.skip_newlines();

            if self.eat(&Token::RightBrace) {
                break;
            }

            let written = Written::after(&entries);
            entries.push(self.object_entry(written)?);

            self.skip_newlines();

            if !self.eat(&Token::Comma) {
                self.skip_newlines();
                // A complete ordinary value wins before considering the next
                // field. Keep shorthand and key parsing unchanged.
                if self.starts_object_property() {
                    continue;
                }
                self.expect(&Token::RightBrace)?;
                break;
            }
        }

        Ok(object_expression(entries))
    }

    fn object_entry(&mut self, written: Written) -> Result<ObjectEntry> {
        if let Some(length) = self.spread_marker_length() {
            self.position += length;
            let source = self.object_value()?;
            return Ok(ObjectEntry::Spread(source));
        }

        let (key, is_identifier) = match self.advance() {
            Token::Str(key) => (key, false),
            Token::StringTemplate(key) => (unescape(&key), false),
            Token::Identifier(key) => (key, true),
            Token::Number(number) => (crate::value::format_number(number), false),
            other => {
                return Err(self.error(format!("Expected a key but found {}", other.describe())));
            }
        };

        let mut offset = 0;
        while matches!(self.peek_at(offset), Token::Newline | Token::Semicolon) {
            offset += 1;
        }
        let value =
            if is_identifier && matches!(self.peek_at(offset), Token::Comma | Token::RightBrace) {
                Expr::Identifier(key.clone())
            } else {
                if !self.starts_number_value(0) {
                    self.expect(&Token::Colon)?;
                }
                let start = self.position;
                let mut value = self.within(true, Self::object_item)?;
                self.items.mark(start, self.position, &mut value);
                self.conditional_member(start, value, Literal::Object, written)
            };
        Ok(ObjectEntry::Property(key, value))
    }

    pub(super) fn starts_object_property(&self) -> bool {
        matches!(
            self.peek(),
            Token::Str(_) | Token::StringTemplate(_) | Token::Identifier(_) | Token::Number(_)
        ) && (self.peek_at(1) == &Token::Colon || self.starts_number_value(1))
    }

    fn starts_number_value(&self, offset: usize) -> bool {
        self.object_values == ObjectValues::NumberLed
            && matches!(self.peek_at(offset), Token::Number(_))
    }

    fn object_value(&mut self) -> Result<Expr> {
        self.within(true, |parser| {
            parser.expression_in(ExpressionContext::ObjectValue)
        })
    }

    pub(super) fn arrow_body(&mut self, list: ParameterList) -> Result<Expr> {
        let items = self.leave_items();
        let body = self.function_body(|parser| {
            if parser.check(&Token::LeftBrace) {
                parser.braced().map(FunctionBody::Block)
            } else {
                parser
                    .expression_body()
                    .map(|body| FunctionBody::Expression(Box::new(body)))
            }
        });
        self.items = items;
        let body = body?;

        Ok(Expr::Function(Arc::new(Function::destructuring(
            None,
            list.parameters,
            list.patterns,
            body,
        ))))
    }

    /// The parameter count of a `lambda` expression starting here, qualified
    /// without consuming tokens or allocating names. Only an ordinary
    /// identifier spelled `lambda`, then nothing or comma-separated ordinary
    /// names, then a `:` qualifies; `lambda` is not reserved.
    ///
    /// The name stays an ordinary identifier wherever accepted syntax owns
    /// that colon: a clause header, subscript start, conditional consequent or
    /// template interpolation; a single name in an object value, where
    /// `lambda next:` is a comma-free property boundary; and a single name
    /// whose colon starts a statement, which statement loops accept directly
    /// after the expression ending at `lambda`: a typed declaration
    /// (`lambda x: int`) or an assertion statement (`lambda assert: x, 1`).
    pub(super) fn lambda_parameter_count(&self) -> Option<usize> {
        if matches!(
            self.context,
            ExpressionContext::Clause | ExpressionContext::Interpolation
        ) || !matches!(self.peek(), Token::Identifier(name) if name == "lambda")
        {
            return None;
        }

        let mut count = 0;
        let mut colon = 1;
        if self.peek_at(colon) != &Token::Colon {
            loop {
                if !matches!(self.peek_at(colon), Token::Identifier(_)) {
                    return None;
                }
                count += 1;
                colon += 1;
                match self.peek_at(colon) {
                    Token::Comma => colon += 1,
                    Token::Colon => break,
                    _ => return None,
                }
            }
        }

        // A single name and its colon keep every accepted reading: the next
        // comma-free property, or a declaration or assertion statement.
        let accepted_colon = count == 1
            && (self.context == ExpressionContext::ObjectValue
                || self.starts_colon_statement_at(1));
        (!accepted_colon).then_some(count)
    }

    /// Parses a lambda that [`Self::lambda_parameter_count`] qualified. It
    /// lowers to exactly the anonymous `(names) => (expression)` function:
    /// untyped parameters and an expression body, where braces are an object.
    fn lambda(&mut self, count: usize) -> Result<Expr> {
        self.advance();
        let mut parameters = Vec::with_capacity(count);
        for index in 0..count {
            if index > 0 {
                self.expect(&Token::Comma)?;
            }
            parameters.push(self.untyped_parameter()?);
        }
        self.expect(&Token::Colon)?;
        let items = self.leave_items();
        let body = self.function_body(Self::expression_body);
        self.items = items;
        let body = body?;

        Ok(Expr::Function(Arc::new(Function {
            name: None,
            parameters,
            body: FunctionBody::Expression(Box::new(body)),
        })))
    }

    pub(super) fn quantifier_at(&self, offset: usize) -> Option<Quantifier> {
        Quantifier::starting(
            self.peek_at(offset),
            self.peek_at(offset + 1),
            self.peek_at(offset + 2),
        )
    }

    fn quantified_operand(&mut self) -> Result<Option<Expr>> {
        if let Some(quantifier) = self.quantifier_at(0) {
            return self.quantified(quantifier).map(Some);
        }
        if let Some(distinct) = self.distinct_quantified()? {
            return Ok(Some(distinct));
        }
        if let Some(equal) = self.equal_quantified()? {
            return Ok(Some(equal));
        }
        if let Some(consecutive) = self.consecutive_quantified()? {
            return Ok(Some(consecutive));
        }
        if let Some(counted) = self.counted()? {
            return Ok(Some(counted));
        }
        match self.binder_quantified()? {
            Some(quantified) => Ok(Some(quantified)),
            None => self.plural(),
        }
    }

    fn quantified(&mut self, quantifier: Quantifier) -> Result<Expr> {
        self.advance();
        self.quantified_group(quantifier)
    }

    fn starts_spelled_class(&self) -> bool {
        matches!(
            (self.peek(), self.peek_at(1)),
            (Token::Identifier(word), Token::Identifier(name))
                if matches!(word.as_str(), "every" | "any" | "all") && name != "is"
        ) && (self.context == ExpressionContext::Clause || self.peek_at(2) != &Token::Colon)
    }

    fn spelled_class(&mut self) -> Result<Expr> {
        if self.if_statements > 0
            && matches!(self.peek(), Token::Identifier(word) if word == "every")
        {
            self.misplace_every();
        }
        self.advance();
        match self.advance() {
            Token::Identifier(name) => Ok(Expr::ClassRef(name)),
            other => Err(self.error(format!("Expected a name but found {}", other.describe()))),
        }
    }

    /// Looks ahead past a balanced `( ... )` for an arrow, which distinguishes
    /// an arrow parameter list from a parenthesised expression.
    fn is_arrow_parameters(&self) -> bool {
        let mut depth = 0usize;
        let mut offset = 0usize;

        loop {
            match self.peek_at(offset) {
                Token::LeftParen | Token::LeftBracket => depth += 1,
                Token::RightParen | Token::RightBracket => {
                    depth -= 1;
                    if depth == 0 {
                        return self.peek_at(offset + 1).is_arrow();
                    }
                }
                Token::Eof => return false,
                _ => {}
            }

            offset += 1;
        }
    }
}
