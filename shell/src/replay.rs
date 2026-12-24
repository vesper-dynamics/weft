//! A scripted peer for the terminal test. Cases are scoped to one async
//! invocation. The production binary has neither a fixture loader nor an
//! environment switch for bypassing the loopback transport.
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::VecDeque, time::Duration};
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};

tokio::task_local! {
    static CASES: RefCell<VecDeque<Value>>;
}

// Peek at the next scripted call without consuming it. The host can gather
// several sources before the first request and the wire remains authoritative.
pub fn observation(id: &str) -> Option<Value> {
    CASES
        .try_with(|q| q.borrow().front()?.get("observations")?.get(id).cloned())
        .ok()
        .flatten()
}

pub fn next() -> Result<Option<Value>> {
    match CASES.try_with(|q| q.borrow_mut().pop_front()) {
        Ok(case) => Ok(Some(case.context("unexpected model call during replay")?)),
        Err(_) => Ok(None),
    }
}

async fn read_request(stream: &mut DuplexStream, port: u16) -> Result<Value> {
    let mut headers = Vec::new();
    while !headers.ends_with(b"\r\n\r\n") {
        ensure!(headers.len() < 16384, "request headers too long");
        headers.push(stream.read_u8().await?);
    }
    let headers = std::str::from_utf8(&headers)?;
    ensure!(headers.starts_with("POST /v1/chat/completions HTTP/1.1\r\n"));
    ensure!(headers.contains(&format!("\r\nHost: 127.0.0.1:{port}\r\n")));
    let size = headers
        .lines()
        .find_map(|s| s.strip_prefix("Content-Length: "))
        .context("missing request length")?
        .parse::<usize>()?;
    ensure!(size <= 65536);
    let mut body = vec![0; size];
    stream.read_exact(&mut body).await?;
    Ok(serde_json::from_slice(&body)?)
}

async fn event(stream: &mut DuplexStream, data: &str) -> Result<()> {
    // Deliberately split JSON strings, UTF-8 and SSE lines across HTTP chunks.
    for part in format!("data: {data}\n\n").as_bytes().chunks(13) {
        stream
            .write_all(format!("{:x}\r\n", part.len()).as_bytes())
            .await?;
        stream.write_all(part).await?;
        stream.write_all(b"\r\n").await?;
    }
    Ok(())
}

pub async fn respond(mut stream: DuplexStream, case: Value, port: u16) -> Result<()> {
    let request = read_request(&mut stream, port).await?;
    let endpoint = if port == 18974 { "worker" } else { "primary" };
    ensure!(matches!(port, 18974 | 11434) && case["model"] == endpoint);
    ensure!(request["model"] == endpoint && request["stream"] == true);
    let messages = request["messages"]
        .as_array()
        .context("expected messages")?;
    ensure!(messages.len() >= 2 && messages[0]["role"] == "system");
    let content = messages[1..]
        .iter()
        .map(|m| {
            m["content"]
                .as_str()
                .map_or_else(|| m.to_string(), str::to_owned)
        })
        .collect::<Vec<_>>()
        .join("\n");
    for key in ["contains", "absent"] {
        for value in case[key].as_array().into_iter().flatten() {
            let phrase = value.as_str().context("expected a string")?;
            ensure!(
                content.contains(phrase) == (key == "contains"),
                "replay assertion {key} {phrase}"
            );
        }
    }
    stream
        .write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n")
        .await?;
    for part in case["parts"].as_array().context("missing response")? {
        if let Some(ms) = part.as_u64() {
            tokio::time::sleep(Duration::from_millis(ms)).await;
        } else {
            let delta = if part.is_object() {
                part.clone()
            } else {
                json!({"content":part})
            };
            let data = json!({"choices":[{"index":0,"delta":delta}]});
            event(&mut stream, &data.to_string()).await?;
        }
    }
    let finish = case["finish"].as_str().unwrap_or("stop");
    let reason = if finish == "disconnect" {
        "stop"
    } else {
        finish
    };
    let data = json!({"choices":[{"index":0,"delta":{},"finish_reason":reason}]});
    event(&mut stream, &data.to_string()).await?;
    // The client closes as soon as [DONE] arrives. Queue the sentinel and
    // HTTP terminator together so a scheduler yield cannot race the close.
    if finish != "disconnect" {
        stream
            .write_all(b"e\r\ndata: [DONE]\n\n\r\n0\r\n\r\n")
            .await?;
    } else {
        stream.write_all(b"0\r\n\r\n").await?;
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "scripts/replay-test.py supplies a controlling PTY and synthetic cases"]
async fn terminal() -> Result<()> {
    if std::env::var("WEFT_REPLAY").as_deref() != Ok("1") {
        return Ok(());
    }
    bd_provider::hook::install(|port| {
        let Some(case) = next()? else {
            return Ok(None);
        };
        let (client, server) = tokio::io::duplex(8192);
        Ok(Some((client, Box::pin(respond(server, case, port)))))
    });
    let cases = serde_json::from_slice(&std::fs::read("steps.json")?)?;
    let args = [
        "--norc",
        "--config",
        "fixture.json",
        "--debug",
        "events.jsonl",
        "--trace",
        "trace.jsonl",
    ];
    CASES
        .scope(RefCell::new(cases), async {
            let status = crate::run(args.into_iter().map(String::from)).await?;
            ensure!(status == 0);
            ensure!(CASES.with(|q| q.borrow().is_empty()), "unused model cases");
            eprintln!("REPLAY COMPLETE");
            Ok(())
        })
        .await
}
