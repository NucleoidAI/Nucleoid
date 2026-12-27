use std::collections::{BTreeMap, BTreeSet};
use std::mem;

use super::level::{Clause, Level, Place, Wait};
use super::{ELSE, LOOPS, THEN};
use crate::lang::ast::counting::{Chains, Suffixes};
use crate::lang::ast::lexer::{Keyword, Token};
use crate::lang::ast::parser::control::{UNTIL, is_identifier};
use crate::lang::ast::parser::is_assignment::begins_expression;
use crate::lang::ast::parser::run::Run;
use crate::lang::ast::parser::searches::{roots_target, search_word};
use crate::lang::ast::parser::{CompoundOp, Parser, QUANTIFIER_WORDS, paths};
use crate::reasoning::Stage;

const IS: &str = "is";

const ASSERT: &str = "assert";

const LAMBDA: &str = "lambda";

#[derive(Clone, Copy, Debug)]
pub(super) struct Word {
    pub(super) index: usize,
    pub(super) assignment: Option<usize>,
    pub(super) place: Place,
    pub(super) may_be_name: bool,
}

#[derive(Debug, Default)]
pub(super) struct Marks {
    pub(super) words: BTreeMap<usize, Word>,
    pub(super) alternates: BTreeSet<usize>,
    pub(super) lines_before_blocks: BTreeMap<usize, usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Before {
    Operator,
    Prefix,
    Operand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum After {
    Name,
    End,
    Suite,
    Either,
    Body,
}

struct Marking<'parser> {
    parser: &'parser Parser,
    chains: Chains<'parser>,
    level: Level,
    outer: Vec<Level>,
    group_end: Option<usize>,
    line_start: usize,
    marks: Marks,
}

pub(super) fn marks(parser: &Parser) -> Marks {
    debug_assert_eq!(parser.position, 0);
    debug_assert_eq!(parser.run, Run::OPTIMIZED);
    let mut marking = Marking {
        parser,
        chains: Chains::new(&parser.tokens, Suffixes::WithPicks),
        level: Level::default(),
        outer: Vec::new(),
        group_end: None,
        line_start: 0,
        marks: Marks::default(),
    };
    for index in 0..parser.tokens.len() {
        marking.read(index);
    }
    marking.finish()
}

fn assigns(token: &Token) -> bool {
    matches!(token, Token::Assign | Token::ColonAssign) || CompoundOp::of(token).is_some()
}

fn begins_loop(word: &str) -> bool {
    LOOPS.contains(&word) || word == UNTIL
}

fn takes_operand(word: &str) -> bool {
    Stage::from_name(word).is_some() || QUANTIFIER_WORDS.contains(&word)
}

fn begins_body(token: &Token) -> bool {
    match token {
        Token::At => true,
        Token::Identifier(name) => name != IS,
        Token::Keyword(keyword) => heads_body(*keyword),
        _ => begins_expression(token),
    }
}

fn heads_body(keyword: Keyword) -> bool {
    match keyword {
        Keyword::Else | Keyword::Of | Keyword::In | Keyword::Catch | Keyword::And | Keyword::Or => {
            false
        }
        Keyword::If
        | Keyword::For
        | Keyword::Class
        | Keyword::Def
        | Keyword::Function
        | Keyword::Return
        | Keyword::Throw
        | Keyword::Delete
        | Keyword::Try
        | Keyword::Pass
        | Keyword::Not
        | Keyword::True
        | Keyword::False
        | Keyword::Null
        | Keyword::Super
        | Keyword::This
        | Keyword::TypeOf
        | Keyword::New => true,
    }
}

impl<'parser> Marking<'parser> {
    fn token(&self, index: usize) -> &'parser Token {
        self.parser.peek_at(index)
    }

    fn token_before(&self, index: usize, steps: usize) -> Option<&'parser Token> {
        index.checked_sub(steps).map(|before| self.token(before))
    }

    fn read(&mut self, index: usize) {
        match self.token(index) {
            token @ (Token::LeftParen | Token::LeftBracket | Token::LeftBrace) => {
                let path = token == &Token::LeftParen && self.follows_dot(index);
                let level = Level::within(&self.level, self.content(index), path);
                self.outer.push(mem::replace(&mut self.level, level));
            }
            Token::RightParen | Token::RightBracket | Token::RightBrace => {
                if self.level.path {
                    self.group_end = Some(index);
                }
                self.level = self.outer.pop().unwrap_or_default();
            }
            Token::Newline => self.end_line(index),
            Token::Semicolon => self.level.end_statement(),
            Token::Comma => self.level.end_item(),
            Token::Question => self.level.await_colon(),
            Token::Colon => self.colon(index),
            Token::Keyword(Keyword::If) if !self.follows_dot(index) => {
                let place = self.place(index);
                self.level.await_word(index, place);
            }
            Token::Keyword(Keyword::Else) if !self.follows_dot(index) => self.alternate(index),
            Token::Assign if self.follows_operator(index) => {}
            token if assigns(token) => self.level.assign(index),
            token if is_identifier(token, THEN) => self.word(index),
            Token::Identifier(_) if !self.follows_dot(index) && self.opens_condition(index) => {
                self.level.await_colon();
            }
            Token::Identifier(_) if self.heads_value(index) => self.level.heads_value = true,
            _ => {}
        }
    }

    fn opens_condition(&mut self, index: usize) -> bool {
        let count = self.chains.prefix_at(index);
        self.parser
            .opens_condition(index, count, &mut self.level.count_end)
    }

    fn finish(mut self) -> Marks {
        if self.level.joined {
            for (_, word) in self.marks.words.range_mut(self.line_start..) {
                word.may_be_name = true;
            }
        }
        self.marks
    }

    fn end_line(&mut self, index: usize) {
        if !self.level.joined {
            self.line_start = index + 1;
        }
        let alternates = self.level.end_line();
        if !alternates.is_empty() && self.parser.has_indented_body(index) {
            let lines = alternates.into_iter().map(|alternate| (alternate, index));
            self.marks.lines_before_blocks.extend(lines);
        }
    }

    fn colon(&mut self, index: usize) {
        if self.level.pair_colon(index) {
            return;
        }
        let ends_condition = self.level.last_clause().is_some_and(|clause| {
            clause.wait != Wait::Delimited
                && self.token(clause.owner) != &ELSE
                && !self.marks.words.contains_key(&clause.owner)
        });
        if mem::take(&mut self.level.heads_value) && !ends_condition {
            self.level.value_colon = Some(index);
        }
        if let Some(clause) = self.level.last_clause_mut() {
            clause.wait = Wait::Delimited;
        }
    }

    fn heads_value(&self, index: usize) -> bool {
        let token = self.token(index);
        let lambda = is_identifier(token, LAMBDA);
        let heads = match self.token(index + 1) {
            Token::Colon => {
                lambda || is_identifier(token, ASSERT) && self.place(index) == Place::Statement
            }
            next => roots_target(next) && (lambda || search_word(token).is_some()),
        };
        heads && !self.follows_dot(index)
    }

    fn content(&self, open: usize) -> Place {
        if self.token(open) != &Token::LeftBrace {
            return Place::Expression;
        }
        match self.token_before(open, 1) {
            Some(Token::Arrow | Token::ThinArrow | Token::RightParen) => Place::Statement,
            _ => self.place(open),
        }
    }

    fn place(&self, start: usize) -> Place {
        let Some(last) = start.checked_sub(1) else {
            return Place::Statement;
        };
        if self.level.place == Place::Expression {
            return Place::Expression;
        }
        let before = self.token(last);
        if let Some(clause) = self.level.last_clause() {
            let word = self.marks.words.get(&clause.owner);
            let continues = before == &ELSE && clause.owner == last;
            if continues || word.is_some_and(|word| word.index == last) {
                return clause.place;
            }
        }
        let begins_statement = match before {
            Token::Newline
            | Token::Indent
            | Token::Dedent
            | Token::Semicolon
            | Token::LeftBrace
            | Token::Keyword(Keyword::Pass) => true,
            Token::Colon => self.level.value_colon != Some(last),
            Token::Identifier(name) if begins_loop(name) && !self.follows_dot(last) => false,
            _ => self.before(start) != Before::Operator,
        };
        if begins_statement {
            Place::Statement
        } else {
            Place::Expression
        }
    }

    fn alternate(&mut self, index: usize) {
        self.level.begin_alternate(index);
        let mut place = Place::Statement;
        while let Some(clause) = self.level.pop_clause() {
            let follows_if = self.token(clause.owner) != &ELSE;
            if self.marks.words.contains_key(&clause.owner)
                || follows_if && clause.wait == Wait::Delimited
            {
                self.marks.alternates.insert(index);
                place = clause.place;
                break;
            }
            if follows_if {
                return;
            }
        }
        self.level.await_word(index, place);
    }

    fn word(&mut self, index: usize) {
        let Some(&Clause { owner, place, wait }) = self.level.last_clause() else {
            return;
        };
        let assignment = match wait {
            Wait::Open => None,
            Wait::Assigned(sign) if self.means_equality(sign, owner) => Some(sign),
            Wait::Assigned(_) | Wait::Delimited => return,
        };
        if self.ends_condition(index, owner) {
            let word = Word {
                index,
                assignment,
                place,
                may_be_name: self.may_be_name(index),
            };
            self.marks.words.insert(owner, word);
        }
    }

    fn may_be_name(&self, index: usize) -> bool {
        let goes_on = self.after(index) == After::Either
            || matches!(
                self.token(index + 1),
                Token::At | Token::Keyword(Keyword::If)
            );
        self.level.joined || goes_on && self.before(index) == Before::Prefix
    }

    fn means_equality(&self, sign: usize, owner: usize) -> bool {
        self.token(sign) == &Token::Assign
            && !self.marks.words.contains_key(&owner)
            && (self.token(owner) != &ELSE || self.parser.spells_elif(owner))
    }

    fn ends_condition(&self, index: usize, owner: usize) -> bool {
        let before = self.before(index);
        match (before, self.after(index)) {
            (Before::Operator, _)
            | (_, After::Name)
            | (Before::Prefix, After::End | After::Suite) => false,
            (_, After::Body) | (Before::Operand, After::Suite) => true,
            (Before::Operand, After::End) => !self.marks.words.contains_key(&owner),
            (Before::Operand | Before::Prefix, After::Either) => {
                !self.stays_name(index, owner, before)
            }
        }
    }

    fn stays_name(&self, index: usize, owner: usize, before: Before) -> bool {
        let word = self.marks.words.get(&owner);
        let doubled = word.is_some_and(|last| {
            last.index + 1 == index && self.before(last.index) == Before::Operand
        });
        let follows_else = self.token(owner) == &ELSE;
        let callable = before == Before::Prefix
            || word.is_some()
            || follows_else && self.parser.starts_line(index);
        doubled || callable && self.touches_bracket(index)
    }

    fn before(&self, index: usize) -> Before {
        let Some(last) = index.checked_sub(1) else {
            return Before::Operator;
        };
        match self.token(last) {
            Token::Identifier(_) | Token::Keyword(_) if self.follows_dot(last) => Before::Operand,
            Token::Keyword(Keyword::True | Keyword::False | Keyword::Null | Keyword::Super) => {
                Before::Operand
            }
            Token::Identifier(name) if name == IS => Before::Operator,
            Token::Identifier(name) if takes_operand(name) && !self.follows_pipe(last) => {
                Before::Prefix
            }
            _ if self.signs_path(last) => Before::Prefix,
            token if token.precedes_regex() => Before::Operator,
            _ => Before::Operand,
        }
    }

    fn after(&self, index: usize) -> After {
        match self.token(index + 1) {
            Token::Dot | Token::At if self.touches_next(index) => After::Name,
            Token::Newline if self.token(index + 2) == &Token::Indent => After::Suite,
            Token::Newline
            | Token::Semicolon
            | Token::RightParen
            | Token::RightBracket
            | Token::RightBrace
            | Token::Dedent
            | Token::Eof
            | Token::Keyword(Keyword::Else) => After::End,
            Token::LeftParen
            | Token::LeftBracket
            | Token::Minus
            | Token::Plus
            | Token::Slash
            | Token::Dot
            | Token::Bang
            | Token::Keyword(Keyword::Not) => After::Either,
            token if begins_body(token) => After::Body,
            _ => After::Name,
        }
    }

    fn follows_dot(&self, index: usize) -> bool {
        match self.token_before(index, 1) {
            Some(Token::DotAssign) => true,
            Some(Token::Dot) => self.token_before(index, 2) != Some(&Token::Dot),
            _ => false,
        }
    }

    fn follows_operator(&self, index: usize) -> bool {
        let names_is = self
            .token_before(index, 1)
            .is_some_and(|token| is_identifier(token, IS));
        !names_is && self.before(index) == Before::Operator
    }

    fn follows_pipe(&self, index: usize) -> bool {
        self.token_before(index, 1) == Some(&Token::Pipe)
    }

    fn touches_next(&self, index: usize) -> bool {
        matches!(self.parser.tokens.get(index..index + 2), Some([word, next])
            if paths::touches(word, next))
    }

    fn touches_bracket(&self, index: usize) -> bool {
        matches!(self.token(index + 1), Token::LeftParen | Token::LeftBracket)
            && self.touches_next(index)
    }

    fn signs_path(&self, sign: usize) -> bool {
        let tokens = &self.parser.tokens;
        let name = sign
            .checked_sub(2)
            .and_then(|dot| tokens.get(dot..=sign))
            .is_some_and(paths::suffixed);
        let group = self.group_end.is_some_and(|close| close + 1 == sign)
            && paths::repetition(self.token(sign)).is_some();
        name || group
    }
}
