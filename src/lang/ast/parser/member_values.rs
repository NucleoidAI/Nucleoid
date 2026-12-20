use super::Parser;
use super::is_assignment::Branches;
use crate::error::Result;
use crate::lang::ast::Expr;

impl Parser {
    pub(super) fn member_value(&mut self, target: &Expr) -> Result<Expr> {
        self.nested_expression_in(self.context, |parser| parser.member_chain(target))
    }

    fn member_chain(&mut self, target: &Expr) -> Result<Expr> {
        let property = self.member_property()?;
        let head = self.member(target.clone(), property);
        let chain = self.postfix_from(head, links(target) + 1)?;
        let end = self.position;
        let continued = self.with_operand(Some(chain), |parser| {
            parser.assignment_expression(Branches::Plain)
        });
        match continued {
            Ok(value) if self.position == end => Ok(value),
            Ok(_) | Err(_) => {
                self.position = end;
                Err(self.error(format!("Unexpected {}", self.peek().describe())))
            }
        }
    }
}

fn links(mut target: &Expr) -> usize {
    let mut links = 0;
    while let Expr::Member { object, .. }
    | Expr::Version {
        reference: object, ..
    } = target
    {
        links += 1;
        target = object;
    }
    links
}
