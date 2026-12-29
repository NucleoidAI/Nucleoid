use regex::Regex;

const GUIDE: &str = include_str!("../texts/guide.md");
const README: &str = include_str!("../../../README.md");
const FEATURES: &str = include_str!("../../../FEATURES.md");
const EXAMPLES: &str = include_str!("../../../docs/examples.md");
const REFERENCE: &str = include_str!("../../../docs/README.md");

const FENCE: &str = "```";
const BUILT_INS: &str = "\n| Object | Members |\n| --- | --- |\n";
const SYNTAX_SUMMARY: &str = "\n## 14. Syntax Summary\n";

const POINTERS: [(&str, &str); 4] = [
    (
        r"\s*\((?:[Aa]ccepted\s+)?\[?NUC\s*\d+[^()]*(?:\([^()]*\)[^()]*)*\)",
        "",
    ),
    (r"[;,]?\s+see\s+\[NUC\s+\d+\]\([^()\s]*\)", ""),
    (r"(?m)^Full detail: .*$", ""),
    (
        r"\[([^\[\]]+)\]\((?:https?:|#|\.\./|[\w./-]+\.\w+)[^()\s]*\)",
        "$1",
    ),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Section {
    pub(super) title: String,
    pub(super) text: String,
}

pub(super) fn sections() -> Result<Vec<Section>, regex::Error> {
    let tour = split(&clean(README)?)
        .into_iter()
        .skip_while(|section| section.title != "What makes it a logic language");
    let tour = tour.take_while(|section| section.title != "Built for language models");
    let examples = split(&clean(EXAMPLES)?).into_iter().filter(|section| {
        section
            .title
            .starts_with(|first: char| first.is_ascii_digit())
    });
    Ok(split(GUIDE)
        .into_iter()
        .chain(tour)
        .chain(split(&clean(FEATURES)?))
        .chain(examples)
        .chain(built_ins()?)
        .filter(|section| section.text.contains(FENCE) || section.title.starts_with("Built-in"))
        .filter(|section| !about_embedding(&section.title))
        .collect())
}

pub(super) fn forms() -> Result<Vec<String>, regex::Error> {
    let (_, summary) = REFERENCE.split_once(SYNTAX_SUMMARY).unwrap_or_default();
    let mut forms: Vec<String> = Vec::new();
    for line in clean(summary)?
        .lines()
        .skip_while(|line| *line != FENCE)
        .skip(1)
        .take_while(|line| *line != FENCE)
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
    {
        match forms.last_mut() {
            Some(form) if line.starts_with(' ') => {
                form.push('\n');
                form.push_str(line);
            }
            _ => forms.push(line.to_owned()),
        }
    }
    Ok(forms)
}

fn built_ins() -> Result<Vec<Section>, regex::Error> {
    let (_, table) = REFERENCE.split_once(BUILT_INS).unwrap_or_default();
    let (table, _) = table.split_once("\n\n").unwrap_or_default();
    Ok(clean(table)?
        .lines()
        .filter_map(|row| row.trim_matches('|').split_once('|'))
        .map(|(name, members)| Section {
            title: format!("Built-in {}", name.trim()),
            text: members.trim().to_owned(),
        })
        .collect())
}

fn clean(markdown: &str) -> Result<String, regex::Error> {
    POINTERS
        .iter()
        .try_fold(markdown.to_owned(), |text, (pattern, replacement)| {
            let cleaned = Regex::new(pattern)?.replace_all(&text, *replacement);
            Ok(cleaned.into_owned())
        })
}

fn split(markdown: &str) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    let mut in_code = false;
    for line in markdown.lines() {
        in_code ^= line.starts_with(FENCE);
        let heading = line
            .strip_prefix('#')
            .map(|line| line.trim_start_matches('#').trim());
        let claim = line
            .strip_prefix("**")
            .and_then(|line| line.strip_suffix("**"));
        match (heading, claim, sections.last_mut()) {
            (Some(title), _, _) if !in_code => sections.push(titled(title)),
            (_, Some(claim), Some(section)) if section.text.trim().is_empty() => {
                section.title = format!("{}: {claim}", section.title);
            }
            (_, Some(claim), Some(section)) if !in_code && section.text.contains(FENCE) => {
                sections.push(titled(claim));
            }
            (_, _, Some(section)) => {
                section.text.push_str(line);
                section.text.push('\n');
            }
            (_, _, None) => {}
        }
    }
    for section in &mut sections {
        section.text = section.text.trim().to_owned();
    }
    sections
}

fn titled(title: &str) -> Section {
    Section {
        title: title.to_owned(),
        text: String::new(),
    }
}

fn about_embedding(title: &str) -> bool {
    title == "Quick start" || title.contains("Rust library") || title.ends_with("from Rust")
}
