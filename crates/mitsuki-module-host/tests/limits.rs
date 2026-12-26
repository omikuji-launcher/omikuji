use std::sync::Arc;
use std::time::Duration;

use anyhow::{Result, bail};
use mitsuki_module::folder::{Check, Entry, FileRead};
use mitsuki_module::http::{Request, Response};
use mitsuki_module::{Call, Game, Question};
use mitsuki_module_host::{Host, Limits, Runtime};
use serde_json::Value;

struct NoHost;

impl Host for NoHost {
    fn fetch(&self, _request: Request) -> Result<Response> {
        bail!("offline")
    }

    fn read_game_file(&self, _read: FileRead) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }

    fn list_game_dir(&self, _path: &str) -> Result<Option<Vec<Entry>>> {
        Ok(None)
    }

    fn game_file_matches(&self, _check: Check) -> Result<Option<bool>> {
        Ok(None)
    }

    fn log(&self, _message: &str) {}
}

fn ask(body: &str) -> String {
    let wat = format!(
        r#"(module
            (memory (export "memory") 1)
            (func (export "api_version") (result i32) (i32.const 1))
            (func (export "alloc") (param i32) (result i32) (i32.const 1024))
            (func (export "answer") (param i32 i32) (result i64) {body}))"#
    );
    let limits = Limits {
        memory_bytes: 1 << 20,
        busy: Duration::from_millis(300),
    };
    let call = Call {
        game: Game {
            slug: String::new(),
            edition: String::new(),
            data_folder: String::new(),
            exe: String::new(),
            config: Value::Null,
        },
        question: Question::PackSizes,
    };
    Runtime::new(limits, None)
        .and_then(|r| r.load(wat.as_bytes()))
        .and_then(|m| m.ask::<Value>(Arc::new(NoHost), &call))
        .unwrap_err()
        .to_string()
}

#[test]
fn caps_memory() {
    let grown = r#"(if (i32.eq (memory.grow (i32.const 100)) (i32.const -1)) (then unreachable))
        (loop br 0) unreachable"#;
    assert!(ask(grown).contains("unreachable"));
}
