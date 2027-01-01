//! Questions asked of a whole expression tree, rather than of one node.
//!
//! Each query visits the children relevant to its question.
//! [`Expression::roots`] stops at a function body because a lambda's parameters
//! are not names the surrounding declaration reads.

mod children;

pub(crate) use children::visit_children;

use crate::error::Result;
use crate::lang::ast::identifier::SNAPSHOT;
use crate::lang::ast::{BinaryOp, BinderGroup, Expr, Folded, FunctionBody, UnaryOp};
use crate::runtime::Runtime;
use crate::scope::Scope;

#[derive(Debug)]
pub struct Expression<'a> {
    pub node: &'a Expr,
}

/// The `$Class` properties one class rule reads.
#[derive(Debug, Default)]
pub(crate) struct ClassReads {
    /// Read live, at a moving history position, or through any other path.
    pub(crate) live: Vec<String>,
    /// Read only at `@first` or `@n`, written directly on `$Class`. A fixed
    /// position never changes during its slot's lifetime.
    pub(crate) fixed: Vec<String>,
}

impl<'a> Expression<'a> {
    #[must_use]
    pub fn new(node: &'a Expr) -> Self {
        Expression { node }
    }

    /// The bare names this expression reads.
    ///
    /// A function body is not descended into: its parameters are bound by the
    /// function, so a rule that passes a lambda does not read them.
    /// Without runtime routing, this syntactic query assumes ordinary calls;
    /// runtime rule checks use context-aware collection for constructor labels.
    #[must_use]
    pub fn roots(&self) -> Vec<String> {
        self.roots_with(false, &|_| false)
    }

    /// Resolve constructor routing without reclassifying function assignments.
    pub(crate) fn roots_with(
        &self,
        constructor: bool,
        resolve: &impl Fn(&Expr) -> bool,
    ) -> Vec<String> {
        let mut found = Vec::new();
        roots(self.node, constructor, resolve, false, &mut found);
        found
    }

    /// Static reference validation must not reject a deliberately deferred
    /// bare-slot version. Its receivers and computed keys are still strict.
    pub(crate) fn required_roots_with(
        &self,
        constructor: bool,
        resolve: &impl Fn(&Expr) -> bool,
    ) -> Vec<String> {
        let mut found = Vec::new();
        roots(self.node, constructor, resolve, true, &mut found);
        found
    }

    /// The first `$Class` this expression mentions, if any.
    #[must_use]
    pub fn class_reference(&self) -> Option<String> {
        self.mentioned_class().map(str::to_owned)
    }

    #[must_use]
    pub(crate) fn mentioned_class(&self) -> Option<&'a str> {
        let mut found = None;
        class_reference(self.node, &mut found);
        found
    }

    /// The `$Class.property` names this expression reads, for the given class.
    #[must_use]
    pub fn class_properties(&self, class: &str) -> Vec<String> {
        let mut reads = ClassReads::default();
        class_properties(self.node, class, false, &mut reads);
        reads.live
    }

    /// The class properties a rule reads, with those it names only at a fixed
    /// history position directly on `$Class` kept apart as anchors.
    pub(crate) fn class_rule_reads(&self, class: &str) -> ClassReads {
        let mut reads = ClassReads::default();
        class_properties(self.node, class, true, &mut reads);
        reads
            .fixed
            .retain(|property| !reads.live.contains(property));
        reads
    }

    /// Validate calls before a static reference check inspects their values.
    /// Like roots, this does not enter deferred function bodies.
    pub(crate) fn check_calls(&self, check: &impl Fn(&Expr) -> Result<()>) -> Result<()> {
        check_calls(self.node, check)
    }
}

fn check_calls(expression: &Expr, check: &impl Fn(&Expr) -> Result<()>) -> Result<()> {
    if matches!(expression, Expr::Call { .. } | Expr::Super(_)) {
        check(expression)?;
    }
    let mut result = Ok(());
    visit_children(expression, &mut |child| {
        if result.is_ok() {
            result = check_calls(child, check);
        }
    });
    result
}

impl Runtime {
    pub(crate) fn expression_roots(
        &self,
        expression: &Expr,
        scope: &Scope,
        assignment_instantiation: bool,
    ) -> Vec<String> {
        let resolve = |call: &Expr| self.is_constructor_call(call, scope);
        let constructor =
            (assignment_instantiation && self.is_instantiation(expression)) || resolve(expression);
        Expression::new(expression).roots_with(constructor, &resolve)
    }

    pub(crate) fn required_expression_roots(
        &self,
        expression: &Expr,
        scope: &Scope,
    ) -> Vec<String> {
        let resolve = |call: &Expr| self.is_constructor_call(call, scope);
        let constructor = self.is_instantiation(expression) || resolve(expression);
        Expression::new(expression).required_roots_with(constructor, &resolve)
    }
}

fn roots(
    expression: &Expr,
    constructor: bool,
    resolve: &impl Fn(&Expr) -> bool,
    required: bool,
    found: &mut Vec<String>,
) {
    match expression {
        Expr::Version { reference, .. }
            if required && matches!(reference.as_ref(), Expr::Identifier(_)) => {}
        Expr::Binary {
            operator: BinaryOp::Is | BinaryOp::IsNot,
            left,
            right,
        } if required && matches!(right.as_ref(), Expr::Identifier(_)) => {
            roots(left, resolve(left), resolve, required, found);
        }
        Expr::Unary {
            operator: UnaryOp::Word,
            operand,
        } if required && matches!(operand.as_ref(), Expr::Identifier(_)) => {}
        Expr::Identifier(name) => found.push(name.clone()),
        Expr::Call { arguments, .. } | Expr::Super(arguments) => {
            if let Expr::Call { callee, .. } = expression {
                if !(required && Folded::of(expression).is_some()) {
                    roots(callee, resolve(callee), resolve, required, found);
                }
            }
            for argument in arguments {
                let value = if constructor {
                    argument
                        .named_argument()
                        .map_or(argument, |(_, value)| value)
                } else {
                    argument
                };
                roots(value, resolve(value), resolve, required, found);
            }
        }
        Expr::Quantified {
            binder,
            collection,
            condition,
            ..
        }
        | Expr::Counted {
            binder,
            collection,
            condition,
            ..
        } => {
            if let Expr::Counted { count, .. } = expression {
                roots(count, resolve(count), resolve, required, found);
            }
            roots(collection, resolve(collection), resolve, required, found);
            bound_roots(condition, &[binder.as_str()], resolve, required, found);
        }
        Expr::Plural { groups, condition } => {
            plural_roots(groups, condition, resolve, required, found);
        }
        Expr::Consecutive { .. } => consecutive_roots(expression, resolve, required, found),
        Expr::Elements { .. } => elements_roots(expression, resolve, required, found),
        _ => visit_children(expression, &mut |child| {
            roots(child, resolve(child), resolve, required, found);
        }),
    }
}

fn plural_roots(
    groups: &[BinderGroup],
    condition: &Expr,
    resolve: &impl Fn(&Expr) -> bool,
    required: bool,
    found: &mut Vec<String>,
) {
    let mut binders = Vec::with_capacity(groups.len());
    for group in groups {
        bound_roots(&group.collection, &binders, resolve, required, found);
        binders.push(group.binder.as_str());
    }
    bound_roots(condition, &binders, resolve, required, found);
}

fn consecutive_roots(
    expression: &Expr,
    resolve: &impl Fn(&Expr) -> bool,
    required: bool,
    found: &mut Vec<String>,
) {
    if let Expr::Consecutive {
        binders,
        collection,
        condition,
        ..
    } = expression
    {
        roots(collection, resolve(collection), resolve, required, found);
        let binders: Vec<&str> = binders.iter().map(String::as_str).collect();
        bound_roots(condition, &binders, resolve, required, found);
    }
}

fn elements_roots(
    expression: &Expr,
    resolve: &impl Fn(&Expr) -> bool,
    required: bool,
    found: &mut Vec<String>,
) {
    if let Expr::Elements { element, clauses } = expression {
        let mut binders = Vec::with_capacity(clauses.len());
        for clause in clauses {
            bound_roots(&clause.collection, &binders, resolve, required, found);
            binders.push(clause.binder.as_str());
            for condition in &clause.conditions {
                bound_roots(condition, &binders, resolve, required, found);
            }
        }
        bound_roots(element, &binders, resolve, required, found);
    }
}

fn bound_roots(
    expression: &Expr,
    binders: &[&str],
    resolve: &impl Fn(&Expr) -> bool,
    required: bool,
    found: &mut Vec<String>,
) {
    let mut bound = Vec::new();
    roots(
        expression,
        resolve(expression),
        resolve,
        required,
        &mut bound,
    );
    found.extend(
        bound
            .into_iter()
            .filter(|name| !binders.contains(&name.as_str())),
    );
}

fn class_reference<'e>(expression: &'e Expr, found: &mut Option<&'e str>) {
    if found.is_some() {
        return;
    }

    match expression {
        Expr::ClassRef(name) => *found = Some(name),
        // A rule written as a lambda still states something about the type, so
        // unlike `roots` this does look inside one.
        Expr::Function(function) => {
            if let FunctionBody::Expression(body) = &function.body {
                class_reference(body, found);
            }
        }
        _ => visit_children(expression, &mut |child| class_reference(child, found)),
    }
}

/// Collects class property reads. With `anchors`, a fixed history read written
/// directly on `$Class` is reported as fixed rather than as a live read.
fn class_properties(expression: &Expr, class: &str, anchors: bool, reads: &mut ClassReads) {
    match expression {
        Expr::Version {
            reference,
            selector,
        } if anchors && selector.is_fixed() => match class_property(reference, class) {
            Some(property) => reads.fixed.push(property.to_string()),
            None => visit_children(expression, &mut |child| {
                class_properties(child, class, anchors, reads);
            }),
        },
        Expr::Member { property, .. } if property == SNAPSHOT => {}
        Expr::Member { object, property }
        | Expr::Transitive {
            object, property, ..
        } => {
            member_properties(object, property, class, anchors, reads);
        }
        Expr::Pick { object, properties } => {
            for property in properties.iter().filter(|property| *property != SNAPSHOT) {
                member_properties(object, property, class, anchors, reads);
            }
        }
        Expr::TransitiveGroup {
            object, properties, ..
        } => {
            for property in properties {
                member_properties(object, property, class, anchors, reads);
            }
        }
        // The method form `OPERAND.NOUN()` reads its callee `OPERAND.NOUN`, so
        // `NOUN of OPERAND` reads what that member read does: the class
        // property `NOUN` for `NOUN of $Class`, otherwise the operand's reads.
        Expr::Of { noun, operand } => {
            member_properties(operand, noun.as_str(), class, anchors, reads);
        }
        Expr::Index { object, index } => {
            if let (Expr::ClassRef(name), Expr::String(property)) =
                (object.as_ref(), index.as_ref())
            {
                if name == class {
                    reads.live.push(property.clone());
                }
            }
            visit_children(expression, &mut |child| {
                class_properties(child, class, anchors, reads);
            });
        }
        _ => visit_children(expression, &mut |child| {
            class_properties(child, class, anchors, reads);
        }),
    }
}

/// The reads of `OBJECT.PROPERTY`: the class property itself when `OBJECT`
/// is `$Class`, otherwise whatever `OBJECT` reads.
fn member_properties(
    object: &Expr,
    property: &str,
    class: &str,
    anchors: bool,
    reads: &mut ClassReads,
) {
    if matches!(object, Expr::ClassRef(name) if name == class) {
        reads.live.push(property.to_string());
    } else {
        class_properties(object, class, anchors, reads);
    }
}

/// The property a version reference names directly on `$Class`, as
/// `$Class.property` or `$Class["property"]`.
fn class_property<'e>(expression: &'e Expr, class: &str) -> Option<&'e str> {
    let (object, property) = match expression {
        Expr::Member { object, property } if property != SNAPSHOT => (object, property),
        Expr::Index { object, index } => match index.as_ref() {
            Expr::String(property) => (object, property),
            _ => return None,
        },
        _ => return None,
    };
    matches!(object.as_ref(), Expr::ClassRef(name) if name == class).then_some(property.as_str())
}
