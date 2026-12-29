use std::io;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::time::timeout;

use crate::error::Error;
use crate::protocol::{Reply, Request};

const LAST_WORDS_TIME: Duration = Duration::from_secs(1);
const LAST_WORDS_BYTES: u64 = 4096;
const OUT_OF_MEMORY: &str = "memory allocation of";

#[derive(Debug, Clone)]
pub struct Launcher {
    pub(crate) program: PathBuf,
    pub(crate) timeout: Duration,
    pub(crate) megabytes: usize,
}

impl Launcher {
    #[must_use]
    pub fn new(program: PathBuf, timeout: Duration, megabytes: usize) -> Self {
        Self {
            program,
            timeout,
            megabytes,
        }
    }
}

#[derive(Debug)]
pub(crate) struct Worker {
    process: Child,
    requests: ChildStdin,
    replies: BufReader<ChildStdout>,
    megabytes: usize,
}

impl Worker {
    pub(crate) fn start(launcher: &Launcher) -> io::Result<Self> {
        let mut command = Command::new(&launcher.program);
        command
            .arg("--worker")
            .arg("--memory")
            .arg(launcher.megabytes.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        without_window(&mut command);
        let mut process = command.spawn()?;
        let (Some(requests), Some(replies)) = (process.stdin.take(), process.stdout.take()) else {
            return Err(io::ErrorKind::BrokenPipe.into());
        };
        Ok(Self {
            process,
            requests,
            replies: BufReader::new(replies),
            megabytes: launcher.megabytes,
        })
    }

    #[must_use]
    pub(crate) fn is_running(&mut self) -> bool {
        matches!(self.process.try_wait(), Ok(None))
    }

    pub(crate) async fn ask(
        &mut self,
        request: &Request<'_>,
        limit: Duration,
    ) -> Result<Reply, Error> {
        match timeout(limit, self.exchange(request)).await {
            Ok(Ok(reply)) => Ok(reply),
            Ok(Err(error)) => Err(self.last_words(&error).await),
            Err(_) => Err(Error::Timeout(limit)),
        }
    }

    async fn exchange(&mut self, request: &Request<'_>) -> io::Result<Reply> {
        let mut line = serde_json::to_vec(request)?;
        line.push(b'\n');
        self.requests.write_all(&line).await?;
        self.requests.flush().await?;
        let mut reply = String::new();
        if self.replies.read_line(&mut reply).await? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(serde_json::from_str(&reply)?)
    }

    async fn last_words(&mut self, error: &io::Error) -> Error {
        let mut words = Vec::new();
        if let Some(stderr) = self.process.stderr.take() {
            let mut stderr = stderr.take(LAST_WORDS_BYTES);
            let read = timeout(LAST_WORDS_TIME, stderr.read_to_end(&mut words)).await;
            if !matches!(read, Ok(Ok(_))) {
                return Error::Crash(error.to_string());
            }
        }
        let words = String::from_utf8_lossy(&words);
        if words.contains(OUT_OF_MEMORY) {
            return Error::Memory(self.megabytes);
        }
        let reason = words.lines().map(str::trim).find(|line| !line.is_empty());
        Error::Crash(reason.map_or_else(|| error.to_string(), str::to_owned))
    }
}

#[cfg(windows)]
fn without_window(command: &mut Command) {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn without_window(_: &mut Command) {}
