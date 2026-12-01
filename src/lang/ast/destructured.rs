use std::fmt;

use super::{Expr, Function, FunctionBody, Parameter};

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListPattern {
    pub parameter: usize,
    pub names: Vec<String>,
}

impl ListPattern {
    #[must_use]
    pub(crate) fn new(parameter: usize, names: Vec<String>) -> Self {
        debug_assert_ne!(names, Vec::<String>::new());
        ListPattern { parameter, names }
    }

    #[must_use]
    pub(crate) fn hidden(&self) -> Parameter {
        Parameter {
            name: format!("[{}]", self.parameter),
            type_name: None,
            default: None,
            rest: false,
        }
    }

    #[must_use]
    pub(crate) fn binds(&self, name: &str) -> bool {
        self.names.iter().any(|bound| bound == name)
    }
}

impl fmt::Display for ListPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[")?;
        for (index, name) in self.names.iter().enumerate() {
            if index > 0 {
                f.write_str(",")?;
            }
            f.write_str(name)?;
        }
        f.write_str("]")
    }
}

impl Function {
    #[must_use]
    pub(crate) fn destructuring(
        name: Option<String>,
        parameters: Vec<Parameter>,
        patterns: Vec<ListPattern>,
        body: FunctionBody,
    ) -> Self {
        debug_assert!(
            patterns
                .iter()
                .all(|pattern| parameters.get(pattern.parameter) == Some(&pattern.hidden()))
        );
        let body = if patterns.is_empty() {
            body
        } else {
            FunctionBody::Expression(Box::new(Expr::Destructured {
                patterns,
                body: Box::new(body),
            }))
        };
        Function {
            name,
            parameters,
            body,
        }
    }

    #[must_use]
    pub(crate) fn split(&self) -> (&[ListPattern], &FunctionBody) {
        if let FunctionBody::Expression(expression) = &self.body {
            if let Expr::Destructured { patterns, body } = expression.as_ref() {
                return (patterns, body);
            }
        }
        (&[], &self.body)
    }

    pub(crate) fn formals(
        &self,
    ) -> impl Iterator<Item = (&Parameter, Option<&ListPattern>)> + Clone {
        let (patterns, _) = self.split();
        self.parameters
            .iter()
            .enumerate()
            .map(move |(position, parameter)| {
                let pattern = patterns
                    .iter()
                    .find(|pattern| pattern.parameter == position);
                (parameter, pattern)
            })
    }
}
