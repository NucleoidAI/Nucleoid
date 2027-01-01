use std::fmt;

use crate::error::{Error, Result};
use crate::lang::ast::{Binding, Decision, Expr};
use crate::nuc::Outcome;
use crate::nuc::suppose::EscapedError;
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::Value;

#[derive(Debug, Clone)]
pub struct Theorem {
    subject: Subject,
    proposition: Expr,
}

#[derive(Debug, Clone)]
enum Subject {
    Named(String),
    Example,
}

impl fmt::Display for Subject {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Subject::Named(name) => write!(formatter, "theorem {name}"),
            Subject::Example => formatter.write_str("example"),
        }
    }
}

enum Verdict {
    Proved,
    Refuted(String),
    NotAProposition,
    Failed(EscapedError),
}

impl Theorem {
    #[must_use]
    pub(crate) fn new(name: String, proposition: Expr) -> Self {
        Theorem {
            subject: Subject::Named(name),
            proposition,
        }
    }

    #[must_use]
    pub(crate) fn example(proposition: Expr) -> Self {
        Theorem {
            subject: Subject::Example,
            proposition,
        }
    }

    #[inline(never)]
    pub(crate) fn run(&self, runtime: &mut Runtime, scope: &mut Scope) -> Result<Outcome> {
        let verdict = runtime.hypothetically(
            scope,
            |runtime, scope| runtime.decide(&self.proposition, scope),
            verdict,
        );
        match verdict {
            Verdict::Proved => Ok(Outcome::null()),
            Verdict::Refuted(counterexample) => Err(Error::type_error(format!(
                "{} is false{counterexample}",
                self.subject
            ))),
            Verdict::NotAProposition => Err(Error::type_error(format!(
                "{} is not a proposition",
                self.subject
            ))),
            Verdict::Failed(escaped) => Err(runtime.thaw_error(escaped)),
        }
    }
}

fn verdict(runtime: &Runtime, decided: Result<Decision>) -> Verdict {
    match decided {
        Ok(Decision::Value(Value::Bool(true))) => Verdict::Proved,
        Ok(Decision::Value(Value::Bool(false))) => Verdict::Refuted(String::new()),
        Ok(Decision::Refuted(bindings)) => Verdict::Refuted(counterexample(runtime, &bindings)),
        Ok(Decision::Value(_)) => Verdict::NotAProposition,
        Err(error) => Verdict::Failed(runtime.escape_error(error)),
    }
}

fn counterexample(runtime: &Runtime, bindings: &[Binding]) -> String {
    let shown: Vec<String> = bindings
        .iter()
        .map(|binding| match runtime.faithful_json(binding.member()) {
            Some(json) => format!("{} = {json}", binding.binder()),
            None => binding.binder().to_string(),
        })
        .collect();
    format!(" for {}", shown.join(", "))
}
