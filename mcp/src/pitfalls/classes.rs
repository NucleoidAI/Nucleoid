#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::iter;

use nucleoid::lang::ast::lexer::{Keyword, Token};
use nucleoid::lang::ast::{Expr, Stmt};
use nucleoid::state::{ClassData, State};

use super::{LENGTH, listed};
use crate::tokens;

#[derive(Debug, Default, PartialEq, Eq)]
struct Pitfalls {
    aliases: Vec<Alias>,
    dropped: Vec<String>,
    parents: Vec<String>,
    shared: Vec<Shared>,
}

#[derive(Debug, PartialEq, Eq)]
struct Alias {
    name: String,
    class: String,
}

#[derive(Debug, PartialEq, Eq)]
struct Shared {
    class: String,
    name: String,
}

pub(super) fn notes(
    tokens: &[Token],
    statements: &[Stmt],
    before: &State,
    after: &State,
) -> impl Iterator<Item = String> {
    let pitfalls = Pitfalls::of(tokens, statements, before, after);
    let notes = [
        pitfalls.aliases_note(after),
        pitfalls.dropped_note(),
        pitfalls.parents_note(),
        pitfalls.shared_note(),
    ];
    notes.into_iter().flatten()
}

impl Pitfalls {
    fn of(tokens: &[Token], statements: &[Stmt], before: &State, after: &State) -> Self {
        let mut pitfalls = Self::default();
        let collections = collections(tokens);
        let assigned: HashSet<&str> = statements.iter().filter_map(assigned_name).collect();
        let is_known = |name: &str| assigned.contains(name) || before.has_variable(name);
        for statement in statements {
            let alias = alias(statement, after);
            let alias = alias.filter(|alias| !collections.contains(alias.name.as_str()));
            pitfalls.aliases.extend(alias);
            match statement {
                Stmt::Class(declaration) => {
                    if let Some(class) = after.class(&declaration.name) {
                        pitfalls.in_header(class, after);
                        pitfalls.in_body(class, is_known);
                    }
                }
                Stmt::Assign { value, .. }
                | Stmt::ValueAssign { value, .. }
                | Stmt::Expression(value) => pitfalls.in_construction(value, after),
                _ => {}
            }
        }
        pitfalls
    }

    fn aliases_note(&self, state: &State) -> Option<String> {
        let names = listed(self.aliases.iter().map(|alias| format!("`{}`", alias.name)))?;
        let Alias { name, class } = self.aliases.first()?;
        let values = match parameter_count(class, state) {
            Some(0) => "",
            _ => "…",
        };
        Some(format!(
            "The class itself and no instance: {names}. An instance needs parentheses: `{name} = {class}({values})`."
        ))
    }

    fn dropped_note(&self) -> Option<String> {
        let values = listed(&self.dropped)?;
        Some(format!(
            "Dropped: {values}. Every property needs a parameter with `this.`, as in `class Room(this.name, this.temp)`."
        ))
    }

    fn parents_note(&self) -> Option<String> {
        let parents = listed(&self.parents)?;
        Some(format!("To inherit, write {parents}."))
    }

    fn shared_note(&self) -> Option<String> {
        let shared = self.shared.iter();
        let names =
            shared.map(|Shared { class, name }| format!("`{name}` in the body of `{class}`"));
        let names = listed(names)?;
        let Shared { class, name } = self.shared.first()?;
        Some(format!(
            "No property, but one variable for all instances: {names}. Write `this.{name} = …` there, or `every {class}.{name} = …` after the class."
        ))
    }

    fn in_header(&mut self, class: &ClassData, state: &State) {
        let name = &class.name;
        if constructing(name, state).is_none_or(|constructing| constructing.name != *name) {
            return;
        }
        for parameter in unused_parameters(class) {
            if state.has_class(parameter) {
                let inheritance = format!("`class {name} extends {parameter}`");
                self.parents.push(inheritance);
            } else {
                self.dropped.push(format!("`{parameter}` for `{name}`"));
            }
        }
    }

    fn in_body(&mut self, class: &ClassData, is_known: impl Fn(&str) -> bool) {
        let is_parameter = |name: &str| class.parameters.iter().any(|known| known.name == name);
        let names = class.constructor.iter().filter_map(assigned_name);
        let shared = names.filter(|name| !is_parameter(name) && !is_known(name));
        self.shared.extend(shared.map(|name| Shared {
            class: class.name.clone(),
            name: name.to_owned(),
        }));
    }

    fn in_construction(&mut self, expression: &Expr, state: &State) {
        match expression {
            Expr::List(items) => {
                for item in items {
                    self.in_construction(item, state);
                }
            }
            Expr::Call { callee, arguments } => {
                if let Expr::Identifier(class) = callee.as_ref()
                    && let Some(known) = parameter_count(class, state)
                {
                    let values = arguments
                        .iter()
                        .filter(|argument| !matches!(argument, Expr::Assign { .. }));
                    let surplus = values.skip(known);
                    self.dropped
                        .extend(surplus.map(|value| format!("`{value}` for `{class}`")));
                }
            }
            _ => {}
        }
    }
}

fn alias(statement: &Stmt, state: &State) -> Option<Alias> {
    match assignment(statement)? {
        (name, Expr::Identifier(class)) if state.has_class(class) => Some(Alias {
            name: name.to_owned(),
            class: class.clone(),
        }),
        _ => None,
    }
}

fn collections(tokens: &[Token]) -> HashSet<&str> {
    let mut names = HashSet::new();
    for (_, following) in tokens::splits(tokens) {
        match following {
            [
                Token::Identifier(name),
                Token::Dot,
                Token::Identifier(_),
                Token::LeftParen,
                ..,
            ]
            | [
                Token::Keyword(Keyword::In | Keyword::Of),
                Token::Identifier(name),
                ..,
            ] => {
                names.insert(name.as_str());
            }
            [
                Token::Identifier(name),
                Token::Dot,
                Token::Identifier(property),
                ..,
            ] if property == LENGTH => {
                names.insert(name.as_str());
            }
            _ => {}
        }
    }
    names
}

fn assigned_name(statement: &Stmt) -> Option<&str> {
    assignment(statement).map(|(name, _)| name)
}

fn assignment(statement: &Stmt) -> Option<(&str, &Expr)> {
    match statement {
        Stmt::Assign {
            target: Expr::Identifier(name),
            value,
        }
        | Stmt::ValueAssign {
            target: Expr::Identifier(name),
            value,
        } => Some((name, value)),
        _ => None,
    }
}

fn unused_parameters(class: &ClassData) -> Vec<&str> {
    let mut used = HashSet::new();
    for statement in &class.constructor {
        match statement {
            Stmt::Assign {
                value: Expr::Identifier(name),
                ..
            } => {
                used.insert(name.as_str());
            }
            Stmt::Pass => {}
            _ => return Vec::new(),
        }
    }
    let names = class.parameters.iter().map(|known| known.name.as_str());
    names.filter(|name| !used.contains(name)).collect()
}

fn constructing<'state>(name: &str, state: &'state State) -> Option<&'state ClassData> {
    let lineage = iter::successors(state.class(name), |class| {
        state.class(class.parent.as_deref()?)
    });
    let lineage: Vec<&ClassData> = lineage.take(state.class_count()).collect();
    let nearest = lineage.iter().find(|class| !class.constructor.is_empty());
    nearest.or(lineage.last()).copied()
}

fn parameter_count(name: &str, state: &State) -> Option<usize> {
    let parameters = &constructing(name, state)?.parameters;
    let collects_all = parameters.iter().any(|parameter| parameter.rest);
    (!collects_all).then_some(parameters.len())
}
