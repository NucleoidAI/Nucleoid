mod index;
mod source;
#[cfg(test)]
mod tests;

use index::Index;
use source::{Section, forms, sections};

const GUIDE: &str = include_str!("texts/guide.md");
const FENCE: &str = "```";
const MAX_FORMS: usize = 8;
const MAX_SECTIONS: usize = 4;
const MAX_CHARACTERS: usize = 6_000;
const TITLE_WEIGHT: usize = 3;

#[derive(Debug)]
pub(crate) struct Docs {
    sections: Index<Section>,
    forms: Index<String>,
}

impl Docs {
    pub(crate) fn new() -> Result<Self, regex::Error> {
        Ok(Self {
            sections: Index::new(sections()?, |section| {
                format!("{} {}", section.title.repeat(TITLE_WEIGHT), section.text)
            }),
            forms: Index::new(forms()?, Clone::clone),
        })
    }

    #[must_use]
    pub(crate) fn guide() -> &'static str {
        GUIDE
    }

    #[must_use]
    pub(crate) fn search(&self, query: &str) -> String {
        let forms = self.forms.best(query, MAX_FORMS);
        let sections = self.sections.best(query, MAX_SECTIONS);
        if forms.is_empty() && sections.is_empty() {
            return format!(
                "Nothing in the documentation matches `{query}`. Try other words, or read nucleoid_guide."
            );
        }
        let syntax = syntax(&forms);
        let mut answer = String::new();
        for section in sections {
            let left = MAX_CHARACTERS.saturating_sub(answer.len() + syntax.len());
            let Some(text) = fitting(&section.text, left) else {
                break;
            };
            answer.push_str("\n\n## ");
            answer.push_str(&section.title);
            answer.push_str("\n\n");
            answer.push_str(text);
        }
        answer.push_str(&syntax);
        answer.trim_start().to_owned()
    }
}

fn syntax(forms: &[&String]) -> String {
    if forms.is_empty() {
        return String::new();
    }
    let mut syntax = format!("\n\n## Syntax\n\n{FENCE}");
    for form in forms {
        syntax.push('\n');
        syntax.push_str(form);
    }
    syntax.push('\n');
    syntax.push_str(FENCE);
    syntax
}

fn fitting(text: &str, characters: usize) -> Option<&str> {
    if text.len() <= characters {
        return Some(text);
    }
    text.match_indices("\n\n")
        .map(|(end, _)| text.get(..end).unwrap_or_default())
        .take_while(|part| part.len() <= characters)
        .filter(|part| part.contains(FENCE) && part.matches(FENCE).count() % 2 == 0)
        .last()
}
