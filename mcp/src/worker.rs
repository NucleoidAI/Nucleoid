use std::io::{self, BufRead, Write};
use std::process;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use crate::model::Model;
use crate::protocol::{Reply, Request};

pub(crate) const STACK_BYTES: usize = 64 * 1024 * 1024;

pub fn work() -> io::Result<()> {
    let (requests, waiting) = mpsc::channel();
    thread::Builder::new()
        .name("runtime".to_owned())
        .stack_size(STACK_BYTES)
        .spawn(move || {
            let _guard = AbortOnPanic;
            answer(&waiting, io::stdout().lock())
        })?;
    for line in io::stdin().lock().lines() {
        if requests.send(line?).is_err() {
            break;
        }
    }
    Ok(())
}

fn answer(requests: &Receiver<String>, mut replies: impl Write) -> io::Result<()> {
    let mut model = Model::new();
    for line in requests {
        let reply = match serde_json::from_str::<Request<'_>>(&line) {
            Ok(request) => model.answer(request),
            Err(error) => Reply::refused(error.to_string()),
        };
        serde_json::to_writer(&mut replies, &reply)?;
        replies.write_all(b"\n")?;
        replies.flush()?;
    }
    Ok(())
}

#[derive(Debug)]
struct AbortOnPanic;

impl Drop for AbortOnPanic {
    fn drop(&mut self) {
        if thread::panicking() {
            process::abort();
        }
    }
}
