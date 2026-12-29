use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const PATIENCE: Duration = Duration::from_secs(60);

pub const LEGACY: &str = "2025-06-18";
pub const MODERN: &str = "2026-07-28";

pub struct Client {
    process: Child,
    requests: Option<ChildStdin>,
    messages: Receiver<Value>,
    kept: Vec<Value>,
    next: u64,
    meta: Option<Value>,
}

#[derive(Debug)]
pub struct Answer {
    pub failed: bool,
    pub text: String,
}

impl Answer {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap_or_else(|_| panic!("no JSON: {}", self.text))
    }

    pub fn world(&self) -> String {
        self.json()["world_id"].as_str().unwrap().to_owned()
    }
}

impl Client {
    pub fn new(arguments: &[&str]) -> Self {
        let mut process = Command::new(env!("CARGO_BIN_EXE_nucleoid-mcp"))
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let requests = process.stdin.take();
        let replies = BufReader::new(process.stdout.take().unwrap());
        let (sender, messages) = mpsc::channel();
        thread::spawn(move || {
            for line in replies.lines().map_while(Result::ok) {
                let message = serde_json::from_str(&line).unwrap_or(Value::String(line));
                if sender.send(message).is_err() {
                    break;
                }
            }
        });
        Self {
            process,
            requests,
            messages,
            kept: Vec::new(),
            next: 0,
            meta: None,
        }
    }

    pub fn legacy(arguments: &[&str]) -> Self {
        let mut client = Self::new(arguments);
        let result = client.initialize(LEGACY);
        assert_eq!(result["result"]["protocolVersion"], LEGACY);
        client
    }

    pub fn modern(arguments: &[&str]) -> Self {
        let mut client = Self::new(arguments);
        client.meta = Some(json!({
            "io.modelcontextprotocol/protocolVersion": MODERN,
            "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "1" },
            "io.modelcontextprotocol/clientCapabilities": {},
        }));
        client
    }

    pub fn initialize(&mut self, version: &str) -> Value {
        let result = self.request(
            "initialize",
            json!({
                "protocolVersion": version,
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "1" },
            }),
        );
        self.write(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        result
    }

    pub fn request(&mut self, method: &str, parameters: Value) -> Value {
        let id = self.send(method, parameters);
        self.receive(id)
    }

    pub fn send(&mut self, method: &str, mut parameters: Value) -> u64 {
        self.next += 1;
        if let Some(meta) = &self.meta {
            parameters["_meta"] = meta.clone();
        }
        let id = self.next;
        self.write(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": parameters,
        }));
        id
    }

    pub fn write(&mut self, message: &Value) {
        let requests = self.requests.as_mut().unwrap();
        writeln!(requests, "{message}").unwrap();
        requests.flush().unwrap();
    }

    pub fn receive(&mut self, id: u64) -> Value {
        let until = Instant::now() + PATIENCE;
        loop {
            if let Some(index) = self.kept.iter().position(|message| message["id"] == id) {
                return self.kept.remove(index);
            }
            let left = until.saturating_duration_since(Instant::now());
            let message = self.messages.recv_timeout(left).unwrap();
            assert!(message.is_object(), "not a message: {message}");
            self.kept.push(message);
        }
    }

    pub fn call(&mut self, tool: &str, arguments: Value) -> Answer {
        let id = self.start(tool, arguments);
        self.finish(id)
    }

    pub fn start(&mut self, tool: &str, arguments: Value) -> u64 {
        let parameters = json!({ "name": tool, "arguments": arguments });
        self.send("tools/call", parameters)
    }

    pub fn finish(&mut self, id: u64) -> Answer {
        let message = self.receive(id);
        let result = &message["result"];
        let content = result["content"]
            .as_array()
            .unwrap_or_else(|| panic!("no result: {message}"));
        Answer {
            failed: result["isError"] == true,
            text: content
                .iter()
                .filter_map(|block| block["text"].as_str())
                .collect(),
        }
    }

    pub fn run(&mut self, code: &str) -> Answer {
        self.call("nucleoid_run", json!({ "code": code }))
    }

    pub fn run_in(&mut self, world: &str, code: &str) -> Answer {
        self.call("nucleoid_run", json!({ "code": code, "world_id": world }))
    }

    pub fn inspect(&mut self, world: &str, view: &str) -> Answer {
        let arguments = json!({ "world_id": world, "view": view });
        self.call("nucleoid_inspect", arguments)
    }

    pub fn close(&mut self) -> (ExitStatus, Duration, String) {
        self.requests = None;
        let started = Instant::now();
        let status = loop {
            if let Some(status) = self.process.try_wait().unwrap() {
                break status;
            }
            assert!(started.elapsed() < PATIENCE, "the server does not stop");
            thread::sleep(Duration::from_millis(5));
        };
        let elapsed = started.elapsed();
        let mut errors = String::new();
        let mut stderr = self.process.stderr.take().unwrap();
        stderr.read_to_string(&mut errors).unwrap();
        (status, elapsed, errors)
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _killed: std::io::Result<()> = self.process.kill();
        let _status: std::io::Result<ExitStatus> = self.process.wait();
    }
}
