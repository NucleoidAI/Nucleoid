use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Class {
    Outside,
    Inside,
}

#[derive(Debug, Default)]
pub(crate) struct Slashes {
    reached: HashMap<(usize, Class), Option<usize>>,
}

fn special(bytes: &[u8], from: usize) -> Option<usize> {
    let rest = bytes.get(from..)?;
    let offset = rest
        .iter()
        .position(|byte| matches!(byte, b'\\' | b'\n' | b'[' | b']' | b'/'))?;
    Some(from + offset)
}

impl Slashes {
    pub(crate) fn terminator(&mut self, raw: &str, after: usize) -> Option<usize> {
        let bytes = raw.as_bytes();
        let mut walked = Vec::new();
        let mut at = after;
        let mut class = Class::Outside;
        let found = loop {
            if let Some(known) = self.reached.get(&(at, class)) {
                break *known;
            }
            walked.push((at, class));
            let Some(index) = special(bytes, at) else {
                break None;
            };
            match (bytes.get(index), class) {
                (Some(b'\\'), _) => {
                    match raw.get(index + 1..).and_then(|rest| rest.chars().next()) {
                        Some(escaped) => at = index + 1 + escaped.len_utf8(),
                        None => break None,
                    }
                }
                (Some(b'['), _) => {
                    at = index + 1;
                    class = Class::Inside;
                }
                (Some(b']'), _) => {
                    at = index + 1;
                    class = Class::Outside;
                }
                (Some(b'/'), Class::Outside) => break Some(index),
                (Some(b'/'), Class::Inside) => at = index + 1,
                _ => break None,
            }
        };
        for node in walked {
            self.reached.insert(node, found);
        }
        found
    }
}
