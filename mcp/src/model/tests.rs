use serde_json::Value;

use super::Model;
use crate::protocol::{Request, Run};

impl Model {
    pub(crate) fn tell(&mut self, code: &str) -> Value {
        let run = Run {
            world: "w-test".to_owned(),
            new: false,
            code: code.to_owned(),
            time: 0,
            twin: None,
            guided: true,
        };
        serde_json::from_str(&self.answer(Request::Run(run)).text).unwrap()
    }
}
