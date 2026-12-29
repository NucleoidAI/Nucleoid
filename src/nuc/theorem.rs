use crate::error::{Error, Result};
use crate::lang::ast::{Binding, Decision, Expr};
use crate::nuc::Outcome;
use crate::nuc::suppose::EscapedError;
use crate::runtime::Runtime;
use crate::scope::Scope;
use crate::value::Value;

#[derive(Debug, Clone)]
pub struct Theorem {
    name: String,
    proposition: Expr,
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
        Theorem { name, proposition }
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
                "theorem {} is false{counterexample}",
                self.name
            ))),
            Verdict::NotAProposition => Err(Error::type_error(format!(
                "theorem {} is not a proposition",
                self.name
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
