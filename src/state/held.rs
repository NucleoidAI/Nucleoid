use crate::history::HistoryKey;
use crate::value::Value;

#[derive(Debug, Clone)]
struct Hold {
    key: HistoryKey,
    before: Option<Value>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Held(Vec<Hold>);

impl Held {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn begin(&mut self, key: &HistoryKey) {
        self.0.push(Hold {
            key: key.clone(),
            before: None,
        });
    }

    pub(crate) fn end(&mut self) -> Option<Value> {
        debug_assert!(!self.is_empty());
        self.0.pop().and_then(|hold| hold.before)
    }

    pub(super) fn keep(&mut self, key: &HistoryKey, before: impl Fn() -> Option<Value>) {
        for hold in &mut self.0 {
            if hold.before.is_none() && hold.key == *key {
                hold.before = before();
            }
        }
    }
}
