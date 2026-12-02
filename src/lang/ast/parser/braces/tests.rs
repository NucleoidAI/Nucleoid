use std::collections::HashMap;

use super::{BRACE_BYTES, Groups};
use crate::lang::ast::lexer::{Extent, Frame, Slashes, brace_frames};

struct Generator(u64);

impl Generator {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % u64::try_from(bound).unwrap()).unwrap()
    }

    fn pieces(&mut self, text: &mut String, count: usize) {
        let pieces = [
            "{",
            "}",
            "{x}",
            "{(/ x)}",
            "(/ ",
            "/x/",
            "\u{e9}",
            "\\",
            "/*",
            "*/",
            "\"",
            "'",
            "`",
            "\n",
            "(",
            ")",
            "[",
            "]",
            " ",
            "a",
            "#",
            "@1",
            ",",
            ":",
            "{\"k\": 1}",
            "{ /*{ ",
            "{a b} ",
            "({true / 2}) ",
            "[{true / 4}]",
        ];
        for _ in 0..count {
            text.push_str(pieces[self.below(pieces.len())]);
        }
    }
}

fn texts() -> Vec<String> {
    let filler = "lorem ipsum {a} dolor ".repeat(60);
    let mut generator = Generator(0x2545_f491_4f6c_dd1d);
    let mut texts = Vec::new();
    for round in 0..240 {
        let mut text = String::new();
        if round % 4 == 0 {
            text.push_str("{\u{e9} ");
        }
        let count = 10 + generator.below(50);
        generator.pieces(&mut text, count);
        if round % 3 != 0 {
            text.push_str("{(/ x)}");
            text.push_str(&filler);
            if round % 2 == 0 {
                text.push('\n');
            }
        }
        let count = generator.below(30);
        generator.pieces(&mut text, count);
        if round % 5 == 0 {
            text.push_str(&"x".repeat(1_100));
        }
        texts.push(text);
    }
    texts
}

#[test]
fn each_brace_reads_only_the_text_after_it() {
    let (mut compared, mut read, mut shared) = (0, 0, 0);
    for text in texts() {
        let lefts: Vec<usize> = text.match_indices('{').map(|(left, _)| left).collect();
        for tokens in [32, 3] {
            let mut forward = Groups::default();
            let ahead: Vec<Option<Extent>> = lefts
                .iter()
                .map(|&left| forward.extent(&text, left, tokens))
                .collect();
            shared += forward.shared.len();
            let mut backward = Groups::default();
            let mut behind: Vec<Option<Extent>> = lefts
                .iter()
                .rev()
                .map(|&left| backward.extent(&text, left, tokens))
                .collect();
            behind.reverse();
            assert_eq!(ahead, behind, "{text:?}");
            for (&left, extent) in lefts.iter().zip(&ahead) {
                let alone = Groups::default().extent(text.get(left..).unwrap(), 0, tokens);
                assert_eq!(alone, *extent, "{text:?} at {left}");
                compared += 1;
                read += usize::from(extent.is_some());
            }
        }
    }
    assert!(compared > 10_000, "{compared}");
    assert!(read > 2_000, "{read}");
    assert!(shared > 1_000, "{shared}");
}

#[test]
fn a_failed_group_before_a_slash_changes_no_extent() {
    let read = Some(Extent { end: 8, tokens: 3 });
    for tail in [100, 127, 128, 129, 999, 1_000, 1_001, 1_100] {
        let tail = "x".repeat(tail);
        for prefix in ["", "{a b} ", "{a b} {1 2} [", "({a b}) (", "{(} {]} "] {
            let raw = format!("{prefix}({{true / 2}}) {tail}");
            let mut groups = Groups::default();
            for (earlier, _) in prefix.match_indices('{') {
                let _: Option<Extent> = groups.extent(&raw, earlier, 32);
            }
            assert_eq!(groups.extent(&raw, prefix.len() + 1, 32), read, "{raw}");
            let far = format!("{raw} /");
            assert_eq!(groups_extent(&far, prefix.len() + 1), None, "{far}");
        }
    }
}

fn groups_extent(raw: &str, left: usize) -> Option<Extent> {
    Groups::default().extent(raw, left, 32)
}

#[test]
fn a_shared_scan_that_reaches_the_string_s_end_is_the_last() {
    for raw in [
        "({{x}}) ".repeat(120),
        "{{x}} [{{x}}] ".repeat(70),
        "{{(".repeat(333),
    ] {
        let inners: Vec<usize> = raw.match_indices("{{").map(|(left, _)| left + 1).collect();
        let mut groups = Groups::default();
        for &inner in &inners {
            let alone = groups_extent(raw.get(inner..).unwrap(), 0);
            assert_eq!(groups.extent(&raw, inner, 32), alone, "{raw:?} at {inner}");
        }
        let first = brace_frames(&raw, inners[0], BRACE_BYTES, &mut Slashes::default());
        assert_eq!(first.end, raw.len(), "{raw:?}");
        let found: HashMap<usize, Frame> = first.found.into_iter().collect();
        assert_eq!(groups.shared, found, "{raw:?}");
    }
}
