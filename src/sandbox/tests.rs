use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    time::Duration,
};

use rmcp::serde_json::{Value, json};

use super::*;

type Requests = Arc<Mutex<Vec<(String, String)>>>;

/// A minimal Docker API: the image is missing until it is pulled, and the
/// command prints to both streams and exits with 3. With `hang` it never exits.
fn fake_daemon(hang: bool) -> (Docker, Requests) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("tcp://{}", listener.local_addr().unwrap());
    let requests = Requests::default();
    let seen = requests.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let seen = seen.clone();
            std::thread::spawn(move || answer(stream.unwrap(), &seen, hang));
        }
    });
    (Docker::connect_with_host(&address).unwrap(), requests)
}

fn answer(mut stream: TcpStream, seen: &Requests, hang: bool) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut request = String::new();
    reader.read_line(&mut request).unwrap();
    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).unwrap();
        if header.trim().is_empty() {
            break;
        }
        if let Some(n) = header.to_lowercase().strip_prefix("content-length:") {
            length = n.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();

    let target = request.rsplit_once(" HTTP").unwrap().0.to_owned();
    let pulled = seen
        .lock()
        .unwrap()
        .iter()
        .any(|(t, _)| t.contains("/images/create"));
    seen.lock()
        .unwrap()
        .push((target.clone(), String::from_utf8(body).unwrap()));

    let path = target.split('?').next().unwrap();
    let (status, body) = match path {
        "POST /containers/create" if !pulled => (404, json!({"message": "No such image"})),
        "POST /containers/create" => (201, json!({"Id": "abc", "Warnings": []})),
        "POST /images/create" => (200, json!({"status": "done"})),
        "POST /containers/abc/attach" => {
            stream
                .write_all(b"HTTP/1.1 101 UPGRADED\r\nConnection: Upgrade\r\nUpgrade: tcp\r\n\r\n")
                .unwrap();
            // Docker's framing: stream number, three zero bytes, big-endian length.
            stream.write_all(b"\x01\0\0\0\0\0\0\x03out").unwrap();
            stream.write_all(b"\x02\0\0\0\0\0\0\x03err").unwrap();
            if hang {
                std::thread::sleep(Duration::from_secs(30));
            }
            return;
        }
        "POST /containers/abc/wait" => (200, json!({"StatusCode": 3})),
        "GET /containers/abc/json" => (200, json!({"State": {"OOMKilled": false}})),
        "POST /containers/abc/start" | "DELETE /containers/abc" => (204, Value::Null),
        other => panic!("unexpected request: {other}"),
    };
    let body = if status == 204 {
        String::new()
    } else {
        body.to_string()
    };
    write!(
        stream,
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
}

fn params(value: Value) -> SandboxParams {
    rmcp::serde_json::from_value(value).unwrap()
}

fn was_removed(requests: &Requests) -> bool {
    let requests = requests.lock().unwrap();
    let (last, _) = requests.last().unwrap();
    last.starts_with("DELETE /containers/abc?") && last.contains("force=true")
}

#[tokio::test]
async fn runs_restricted_by_default_and_cleans_up() {
    let (docker, requests) = fake_daemon(false);
    let text = exec(
        &docker,
        params(json!({"command": "echo hi", "image": "alpine"})),
        "s1",
        std::future::pending(),
    )
    .await
    .unwrap();
    assert_eq!(
        text,
        "exit code: 3\n--- stdout ---\nout\n--- stderr ---\nerr"
    );
    assert!(was_removed(&requests));

    let requests = requests.lock().unwrap();
    let pull = &requests
        .iter()
        .find(|(t, _)| t.contains("/images/"))
        .unwrap()
        .0;
    assert!(pull.contains("fromImage=alpine%3Alatest"), "{pull}");

    let creates: Vec<_> = requests
        .iter()
        .filter(|(t, _)| t.starts_with("POST /containers/create"))
        .collect();
    assert_eq!(creates.len(), 2, "created again after the pull");
    let config: Value = rmcp::serde_json::from_str(&creates[1].1).unwrap();
    assert_eq!(config["Cmd"], json!(["echo hi"]));
    assert_eq!(config["Labels"][SESSION_LABEL], "s1");
    let host = &config["HostConfig"];
    assert_eq!(host["NetworkMode"], "none");
    assert_eq!(host["Memory"], 256 * 1024 * 1024);
    assert_eq!(host["MemorySwap"], host["Memory"]);
    assert_eq!(host["PidsLimit"], PIDS_LIMIT);
}

#[tokio::test]
async fn timeout_returns_partial_output_and_cleans_up() {
    let (docker, requests) = fake_daemon(true);
    let text = exec(
        &docker,
        params(json!({"command": "sleep 99", "timeout_secs": 1})),
        "s1",
        std::future::pending(),
    )
    .await
    .unwrap();
    assert!(text.starts_with("timed out after 1 s"), "{text}");
    assert!(text.contains("out"));
    assert!(was_removed(&requests));
}

#[tokio::test]
async fn cancelling_cleans_up() {
    let (docker, requests) = fake_daemon(true);
    let error = exec(
        &docker,
        params(json!({"command": "sleep 99"})),
        "s1",
        tokio::time::sleep(Duration::from_millis(500)),
    )
    .await
    .unwrap_err();
    assert_eq!(error.to_string(), "cancelled");
    assert!(was_removed(&requests));
}

#[tokio::test]
async fn limits_that_would_mean_unlimited_are_refused() {
    let (docker, requests) = fake_daemon(false);
    for bad in [
        json!({"command": "x", "memory_mb": 0}),
        json!({"command": "x", "timeout_secs": 0}),
        json!({"command": "x", "timeout_secs": 601}),
    ] {
        let result = exec(&docker, params(bad), "s1", std::future::pending()).await;
        assert!(result.unwrap_err().to_string().contains("must be between"));
    }
    assert!(requests.lock().unwrap().is_empty());
}

#[test]
fn only_untagged_images_get_a_tag() {
    assert_eq!(with_tag("alpine"), "alpine:latest");
    assert_eq!(with_tag("alpine:3.20"), "alpine:3.20");
    assert_eq!(with_tag("localhost:5000/app"), "localhost:5000/app:latest");
    assert_eq!(with_tag("app@sha256:00"), "app@sha256:00");
}

/// Run with `cargo test -- --ignored` while Kiri is running.
#[tokio::test]
#[ignore = "needs a running Kiri daemon"]
async fn real_daemon() {
    let docker = connect().await.unwrap();
    let run = |value| exec(&docker, params(value), "test", std::future::pending());

    let text = run(json!({"command": "echo out; echo err >&2; exit 3"})).await;
    assert_eq!(
        text.unwrap(),
        "exit code: 3\n--- stdout ---\nout\n--- stderr ---\nerr"
    );

    let text = run(json!({"command": "ls /sys/class/net"})).await.unwrap();
    assert!(!text.contains("eth0"), "{text}");

    let text = run(json!({"command": "sleep 30", "timeout_secs": 1})).await;
    assert!(text.unwrap().starts_with("timed out"));

    let options = ListContainersOptions {
        all: true,
        filters: Some(HashMap::from([(
            "label".to_owned(),
            vec![format!("{SESSION_LABEL}=test")],
        )])),
        ..Default::default()
    };
    let left = docker.list_containers(Some(options)).await.unwrap();
    assert!(left.is_empty(), "sandboxes left behind");
}
