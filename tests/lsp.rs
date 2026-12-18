use lsp_server::{Connection, Message, Notification, Request, RequestId};
use serde_json::{Value, json};
use std::process::{Command, Stdio};
use std::time::Duration;

#[test]
fn symbols_follow_unsaved_edits() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_maki"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = std::io::BufReader::new(child.stdout.take().unwrap());
    let (client, server) = Connection::memory();
    std::thread::spawn(move || {
        while let Ok(message) = server.receiver.recv() {
            message.write(&mut input).unwrap();
            if matches!(message, Message::Request(_)) {
                server
                    .sender
                    .send(Message::read(&mut output).unwrap().unwrap())
                    .unwrap();
            }
        }
    });
    let request = |id: i32, method: &str, params: Value| {
        client
            .sender
            .send(Request::new(id.into(), method.into(), params).into())
            .unwrap();
        let Message::Response(response) = client
            .receiver
            .recv_timeout(Duration::from_secs(10))
            .unwrap()
        else {
            panic!("expected response")
        };
        assert_eq!(response.id, RequestId::from(id));
        assert!(response.error.is_none(), "{:?}", response.error);
        response.result.unwrap_or(Value::Null)
    };
    let notify = |method: &str, params: Value| {
        client
            .sender
            .send(Notification::new(method.into(), params).into())
            .unwrap();
    };
    request(1, "initialize", json!({"capabilities":{}}));
    notify("initialized", json!({}));
    let uri = "file:///note.maki";
    notify(
        "textDocument/didOpen",
        json!({"textDocument":{"uri":uri,"languageId":"maki","version":1,"text":"= 문서\n== 처음"}}),
    );
    let symbols = |id| {
        request(
            id,
            "textDocument/documentSymbol",
            json!({"textDocument":{"uri":uri}}),
        )
    };
    assert_eq!(symbols(2)[1]["name"], "처음");
    notify(
        "textDocument/didChange",
        json!({"textDocument":{"uri":uri,"version":2},"contentChanges":[{"text":"= 문서\n== 한🙂"}]}),
    );
    let edited = symbols(3);
    assert_eq!(edited[1]["name"], "한🙂");
    assert_eq!(
        edited[1]["location"]["range"]["end"],
        json!({"line":1,"character":6})
    );
    request(4, "shutdown", Value::Null);
    notify("exit", Value::Null);
    drop(client);
    assert!(child.wait().unwrap().success());
}
