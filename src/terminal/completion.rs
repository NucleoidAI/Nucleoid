use std::collections::BTreeSet;
use std::fmt::Display;

use nucleoid::Runtime;
use nucleoid::graph::NodeKind;
use nucleoid::lang::ast::lexer::Token;
use tui_textarea::{CursorMove, TextArea};

use super::editor;
use crate::continuation::accepted_tokens;

const WORDS: &[&str] = &[
    "and",
    "assert",
    "catch",
    "class",
    "def",
    "delete",
    "elif",
    "else",
    "enum",
    "except",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "in",
    "lambda",
    "new",
    "not",
    "null",
    "of",
    "or",
    "pass",
    "repeat",
    "return",
    "self",
    "super",
    "suppose",
    "then",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "undefined",
    "while",
    "Array",
    "Boolean",
    "Class",
    "Date",
    "Function",
    "JSON",
    "List",
    "Math",
    "Number",
    "Object",
    "RegExp",
    "String",
];
const COMMANDS: &[&str] = &[
    ".chat", ".clear", ".dot", ".editor", ".errors", ".exit", ".graph", ".help", ".json", ".load",
    ".now", ".quit", ".redo", ".save", ".state", ".steps", ".table", ".trace", ".undo",
];
/// Read-only queries that lists and class instance lists share.
const LIST_MEMBERS: &[&str] = &[
    "length",
    "map",
    "filter",
    "partition",
    "clusters",
    "count",
    "reduce",
    "sum",
    "product",
    "cumsum",
    "takeWhile",
    "dropWhile",
    "average",
    "median",
    "variance",
    "stdev",
    "quantile",
    "max",
    "min",
    "distinct",
    "mode",
    "maxBy",
    "minBy",
    "sortBy",
    "some",
    "every",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "includes",
    "indexOf",
    "lastIndexOf",
    "at",
    "slice",
    "concat",
    "zip",
    "chunk",
    "transpose",
    "windows",
    "repeat",
    "rotateLeft",
    "rotateRight",
    "join",
    "flatMap",
    "flat",
];
/// Members only a class's instance list has.
const INSTANCE_LIST_MEMBERS: &[&str] = &["list", "all"];
const OBJECT_MEMBERS: &[&str] = &["entries", "keys", "values"];

pub(super) struct Completion {
    pub candidates: Vec<String>,
    pub selected: usize,
    pub row: usize,
    pub start: usize,
    end: usize,
}

impl Completion {
    pub(super) fn find(runtime: &Runtime, editor: &TextArea<'_>, explicit: bool) -> Option<Self> {
        if editor.is_selecting() {
            return None;
        }
        let (row, column) = editor.cursor();
        let line: Vec<char> = editor
            .lines()
            .get(row)
            .map(|text| text.chars().collect())
            .unwrap_or_default();
        let column = column.min(line.len());
        let (head, tail) = line.split_at(column);
        let start = column
            - head
                .iter()
                .rev()
                .take_while(|&&character| word(character))
                .count();
        let end = column
            + tail
                .iter()
                .take_while(|&&character| word(character))
                .count();
        let (before, prefix) = head.split_at(start);
        let prefix: String = prefix.iter().collect();
        if prefix.is_empty() && !explicit {
            return None;
        }
        let before: String = before.iter().collect();
        if !code_position(editor, row, column) {
            return None;
        }
        let candidates = if row == 0 && before.trim().is_empty() && prefix.starts_with('.') {
            COMMANDS.iter().map(|name| (*name).to_owned()).collect()
        } else {
            names(runtime, &prefix)
        };
        let candidates: Vec<_> = candidates
            .into_iter()
            .filter(|candidate| {
                candidate.starts_with(&prefix)
                    && candidate != &prefix
                    && candidate.chars().all(word)
            })
            .collect();
        (!candidates.is_empty()).then_some(Self {
            candidates,
            selected: 0,
            row,
            start,
            end,
        })
    }

    pub(super) fn select(&mut self, forward: bool) {
        let length = self.candidates.len();
        self.selected = if forward {
            (self.selected + 1) % length
        } else {
            (self.selected + length - 1) % length
        };
    }

    pub(super) fn apply(&self, editor: &mut TextArea<'_>) {
        let Some(candidate) = self.candidates.get(self.selected) else {
            return;
        };
        editor.move_cursor(CursorMove::Jump(
            u16::try_from(self.row).unwrap_or(u16::MAX),
            u16::try_from(self.start).unwrap_or(u16::MAX),
        ));
        editor.delete_str(self.end - self.start);
        editor.insert_str(candidate);
    }
}

fn names(runtime: &Runtime, prefix: &str) -> BTreeSet<String> {
    let mut candidates: BTreeSet<String> = WORDS.iter().map(|name| (*name).to_owned()).collect();
    for node in runtime.graph.nodes() {
        match node.kind {
            NodeKind::Variable | NodeKind::Function | NodeKind::Object | NodeKind::Property => {
                candidates.insert(node.key.to_string());
            }
            NodeKind::Class => {
                candidates.insert(node.key.to_string());
                candidates.insert(node.key.as_str().trim_start_matches('$').to_owned());
            }
            _ => {}
        }
    }
    if let Some((owner, _)) = prefix.rsplit_once('.') {
        add_members(runtime, owner, &mut candidates);
    }
    candidates
}

fn word(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '$' | '.')
}

fn code_position(editor: &TextArea<'_>, row: usize, column: usize) -> bool {
    const CURSOR_MARKER: &str = "__nucleoid_completion_cursor";
    let mut source = editor::source_before_cursor(editor);
    source.push(' ');
    source.push_str(CURSOR_MARKER);
    accepted_tokens(&source).is_some_and(|tokens| {
        tokens.into_iter().any(|spanned| {
            spanned.position.line == row + 1
                && spanned.position.column == column + 2
                && matches!(spanned.token, Token::Identifier(name) if name == CURSOR_MARKER)
        })
    })
}

fn add_members(runtime: &Runtime, owner: &str, candidates: &mut BTreeSet<String>) {
    let mut path = owner.split('.');
    let root = path.next().unwrap_or_default();
    let mut value = runtime.state.variable(root);
    for property in path {
        value = value.and_then(|value| match value {
            nucleoid::Value::Object(id) => runtime.state.property(id, property),
            _ => None,
        });
    }
    if let Some(nucleoid::Value::Object(id)) = value {
        if let Some(object) = runtime.state.object(id) {
            offer(candidates, owner, object.properties.keys());
            if let Some(class) = object
                .class
                .as_deref()
                .and_then(|name| runtime.state.class(name))
            {
                offer(candidates, owner, class.methods.keys());
            }
        }
    }
    // A class name that no variable shadows is its instance list.
    let instance_list = value.is_none() && runtime.state.class(owner).is_some();
    let members: &[&str] = match owner {
        "Math" => &[
            "abs", "ceil", "floor", "round", "min", "max", "sqrt", "pow", "PI", "E", "clamp",
            "lerp",
        ],
        _ => match value {
            Some(nucleoid::Value::List(_)) => LIST_MEMBERS,
            None if instance_list => LIST_MEMBERS,
            Some(nucleoid::Value::String(_)) => &[
                "length",
                "includes",
                "indexOf",
                "countMatches",
                "slice",
                "split",
                "trim",
                "toUpperCase",
                "toLowerCase",
                "replace",
                "replaceAll",
                "padStart",
                "padEnd",
            ],
            Some(nucleoid::Value::Number(_)) => &["toFixed"],
            _ => &[],
        },
    };
    offer(candidates, owner, members);
    if instance_list {
        offer(candidates, owner, INSTANCE_LIST_MEMBERS);
    }
    if owner == "Object" && value.is_none() {
        offer(candidates, owner, OBJECT_MEMBERS);
    }
}

fn offer(
    candidates: &mut BTreeSet<String>,
    owner: &str,
    members: impl IntoIterator<Item: Display>,
) {
    candidates.extend(
        members
            .into_iter()
            .map(|member| format!("{owner}.{member}")),
    );
}

#[cfg(test)]
mod tests;
