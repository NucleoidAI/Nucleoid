use std::mem;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Place {
    #[default]
    Statement,
    Expression,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Wait {
    Open,
    Assigned(usize),
    Delimited,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Clause {
    pub(super) owner: usize,
    pub(super) place: Place,
    pub(super) wait: Wait,
}

#[derive(Debug)]
enum Part {
    Clause(Clause),
    Colon,
}

#[derive(Debug, Default)]
pub(super) struct Level {
    pub(super) place: Place,
    pub(super) path: bool,
    pub(super) joined: bool,
    pub(super) heads_value: bool,
    pub(super) value_colon: Option<usize>,
    pub(super) count_end: usize,
    alternates: Vec<usize>,
    parts: Vec<Part>,
    colons: usize,
}

impl Level {
    pub(super) fn within(outer: &Level, place: Place, path: bool) -> Self {
        Level {
            place,
            path,
            joined: outer.joined || place == Place::Expression,
            ..Self::default()
        }
    }

    pub(super) fn begin_alternate(&mut self, index: usize) {
        self.alternates.push(index);
    }

    pub(super) fn end_line(&mut self) -> Vec<usize> {
        self.end_statement();
        mem::take(&mut self.alternates)
    }

    pub(super) fn end_statement(&mut self) {
        self.parts.clear();
        self.colons = 0;
        self.heads_value = false;
    }

    pub(super) fn end_item(&mut self) {
        if self.colons == 0 {
            self.parts.clear();
        }
    }

    pub(super) fn await_word(&mut self, owner: usize, place: Place) {
        self.parts.push(Part::Clause(Clause {
            owner,
            place,
            wait: Wait::Open,
        }));
    }

    pub(super) fn await_colon(&mut self) {
        self.parts.push(Part::Colon);
        self.colons += 1;
    }

    pub(super) fn pair_colon(&mut self, index: usize) -> bool {
        if self.colons == 0 {
            return false;
        }
        let opener = self
            .parts
            .iter()
            .rposition(|part| matches!(part, Part::Colon));
        debug_assert!(opener.is_some());
        self.parts.truncate(opener.unwrap_or_default());
        self.colons -= 1;
        self.value_colon = Some(index);
        true
    }

    pub(super) fn assign(&mut self, sign: usize) {
        if let Some(clause) = self.last_clause_mut() {
            if clause.wait == Wait::Open {
                clause.wait = Wait::Assigned(sign);
            }
        }
    }

    pub(super) fn last_clause(&self) -> Option<&Clause> {
        match self.parts.last() {
            Some(Part::Clause(clause)) => Some(clause),
            Some(Part::Colon) | None => None,
        }
    }

    pub(super) fn last_clause_mut(&mut self) -> Option<&mut Clause> {
        match self.parts.last_mut() {
            Some(Part::Clause(clause)) => Some(clause),
            Some(Part::Colon) | None => None,
        }
    }

    pub(super) fn pop_clause(&mut self) -> Option<Clause> {
        let clause = self.last_clause().copied()?;
        self.parts.pop();
        Some(clause)
    }
}
