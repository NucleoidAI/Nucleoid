use super::OperatorFunctions;
use crate::lang::ast::lexer::tokenize;
use crate::lang::ast::parser::run::Run;
use crate::lang::ast::parser::{Parser, parse_expression};
use crate::lang::ast::{Expr, Function, FunctionBody};

const SPELLINGS: [&str; 16] = [
    "+", "-", "*", "%", "**", "==", "!=", "===", "!==", "<", "<=", ">", ">=", "&&", "||", "??",
];

fn parser(source: &str, run: Run) -> Parser {
    Parser {
        run,
        ..Parser::new(tokenize(source).unwrap())
    }
}

fn between_parameters(written: Expr) -> Expr {
    let parameter = |operand: Box<Expr>| match *operand {
        Expr::Identifier(name) if name == "left" => Box::new(Function::unnamed_parameter()),
        Expr::Identifier(name) if name == "right" => Box::new(Function::right_parameter()),
        other => panic!("unexpected operand {other:?}"),
    };
    match written {
        Expr::Binary {
            operator,
            left,
            right,
        } => Expr::Binary {
            operator,
            left: parameter(left),
            right: parameter(right),
        },
        Expr::Logical {
            operator,
            left,
            right,
        } => Expr::Logical {
            operator,
            left: parameter(left),
            right: parameter(right),
        },
        other => panic!("unexpected node {other:?}"),
    }
}

#[test]
fn only_the_operator_runs_read_operator_functions() {
    for run in [Run::ACCEPTED, Run::ABBREVIATED, Run::ARGUMENT_ROWED] {
        assert_eq!(run.operator_functions, OperatorFunctions::Accepted);
    }
    assert_eq!(
        Run {
            operator_functions: OperatorFunctions::Accepted,
            ..Run::OPERATED
        },
        Run::ABBREVIATED
    );
    assert_eq!(
        Run {
            operator_functions: OperatorFunctions::Accepted,
            ..Run::ROWED_OPERATED
        },
        Run::ARGUMENT_ROWED
    );
    assert_eq!(
        Run::OPERATED.without_members().operator_functions,
        OperatorFunctions::Read
    );
}

#[test]
fn the_body_is_the_node_the_operator_builds_between_two_parameters() {
    for spelling in SPELLINGS {
        let mut operated = parser(&format!("({spelling})"), Run::OPERATED);
        let Some(Expr::Function(function)) = operated.operator_function() else {
            panic!("({spelling}) is not an operator function");
        };
        assert_eq!(operated.position, 3, "{spelling}");
        assert_eq!(function.name, None);
        assert_eq!(function.parameters.len(), 2, "{spelling}");
        assert!(function.parameters.iter().all(|parameter| {
            parameter.type_name.is_none() && parameter.default.is_none() && !parameter.rest
        }));
        assert_eq!(function.selector_path(), None);
        let written = parse_expression(&format!("left {spelling} right")).unwrap();
        assert_eq!(
            function.body,
            FunctionBody::Expression(Box::new(between_parameters(written))),
            "{spelling}"
        );
    }
}

#[test]
fn the_accepted_runs_leave_the_form_to_grouping() {
    for spelling in SPELLINGS {
        let source = format!("({spelling})");
        for run in [Run::ACCEPTED, Run::ABBREVIATED, Run::ARGUMENT_ROWED] {
            let mut accepted = parser(&source, run);
            assert_eq!(accepted.operator_function(), None, "{source}");
            assert_eq!(accepted.position, 0);
        }
        assert!(
            parser(&source, Run::ROWED_OPERATED)
                .operator_function()
                .is_some()
        );
    }
}

#[test]
fn the_runs_start_for_three_tokens_or_a_template() {
    let mentions = |source: &str| parser(source, Run::ACCEPTED).mentions_operator_functions();
    for spelling in SPELLINGS {
        for source in [
            format!("f = ({spelling})"),
            format!("f = ( {spelling} )"),
            format!("xs.reduce(\n    ({spelling}\n    ), 0)"),
            format!("f = (/* note */ {spelling} # aside\n)"),
        ] {
            assert!(mentions(&source), "{source}");
        }
        for source in [
            format!("f = ({spelling} 1)"),
            format!("f = (1 {spelling})"),
            format!("f = '({spelling})'"),
            format!("f = [{spelling}]"),
        ] {
            assert!(!mentions(&source), "{source}");
        }
    }
    for source in ["f = (/)", "f = (!)", "f = (and)", "f = (=)", "f = (|>)", ""] {
        assert!(!mentions(source), "{source}");
    }
    for source in ["x = `${(+)}`", "x = f\"{1}\"", "x = \"$y\""] {
        assert!(mentions(source), "{source}");
    }
}
