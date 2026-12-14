//! Local model calls only. Never treat model output as an executable action.
use super::*;
use naxios_storage::LocalRoute;
use reqwest::blocking::{Client, Response};
use std::{io::Read, time::Duration};

fn invalid(msg: &str) -> CoreError {
    CoreError::InvalidInput(msg.into())
}
fn unavailable() -> CoreError {
    invalid("Local runtime unavailable. Check the port and retry.")
}
fn operation(op: &str) -> CoreResult<&'static str> {
    Ok(match op {
        "commit" => "Draft a concise conventional commit title and body for the supplied changes.",
        "classification" => {
            "Classify this issue by type and priority. Explain your recommendation."
        }
        "review" => "Review this code for defects. Suggest concrete tests.",
        "docs" => "Draft documentation for the supplied code. Do not invent details.",
        "conflicts" => "Explain this conflict and propose a resolution preserving both intents.",
        _ => return Err(invalid("Select a supported operation")),
    })
}
fn valid_model(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty()
        && name.len() <= 256
        && !name.chars().any(char::is_control)
        && !name.to_ascii_lowercase().contains("cloud")
        && !name.contains("://")
}
fn endpoint(provider: &str, port: u16) -> CoreResult<String> {
    if !matches!(provider, "ollama" | "llama.cpp") || port < 1024 {
        return Err(invalid(
            "Select Ollama or llama.cpp and a port between 1024 and 65535",
        ));
    }
    Ok(format!("http://127.0.0.1:{port}"))
}
fn client() -> CoreResult<Client> {
    Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(2))
        .timeout(Duration::from_secs(90))
        .build()
        .map_err(|_| unavailable())
}
fn decode(res: Result<Response, reqwest::Error>) -> CoreResult<Value> {
    let response = res.map_err(|_| unavailable())?;
    if !response.status().is_success() {
        return Err(invalid(
            "Local runtime rejected the request. Check the model and retry.",
        ));
    }
    let mut data = Vec::new();
    response
        .take(1_048_577)
        .read_to_end(&mut data)
        .map_err(|_| unavailable())?;
    if data.len() > 1_048_576 {
        return Err(invalid("Local response exceeds 1 MiB"));
    }
    serde_json::from_slice(&data).map_err(|_| invalid("Unexpected local runtime response"))
}
pub fn models(provider: &str, port: u16) -> CoreResult<Vec<String>> {
    let root = endpoint(provider, port)?;
    let ollama = provider == "ollama";
    let path = if ollama { "/api/tags" } else { "/v1/models" };
    let result = decode(
        client()?
            .get(format!("{root}{path}"))
            .timeout(Duration::from_secs(5))
            .send(),
    )?;
    let entries = result[if ollama { "models" } else { "data" }]
        .as_array()
        .ok_or(invalid("Unexpected model list"))?;
    let mut ids: Vec<_> = entries
        .iter()
        .filter(|v| v["remote_model"].is_null() && v["remote_host"].is_null())
        .filter_map(|v| v[if ollama { "name" } else { "id" }].as_str())
        .filter(|id| valid_model(id))
        .map(String::from)
        .collect();
    ids.sort();
    ids.dedup();
    Ok(ids)
}

pub struct Request {
    route: LocalRoute,
    input: String,
}
impl Request {
    pub fn run(self) -> CoreResult<Value> {
        let r = self.route;
        let root = endpoint(&r.provider, r.port)?;
        if !models(&r.provider, r.port)?.contains(&r.model) {
            return Err(invalid(
                "Model no longer available. Refresh the list and select a replacement.",
            ));
        }
        let ollama = r.provider == "ollama";
        let path = if ollama {
            "/api/chat"
        } else {
            "/v1/chat/completions"
        };
        let mut payload = json!({"model":r.model,"stream":false,"messages":[
 {"role":"system","content":operation(&r.operation)?},{"role":"user","content":self.input}]});
        if ollama {
            payload["options"] = json!({"num_predict":1024})
        } else {
            payload["max_tokens"] = json!(1024)
        }
        let result = decode(
            client()?
                .post(format!("{root}{path}"))
                .json(&payload)
                .send(),
        )?;
        let message = if ollama {
            &result["message"]
        } else {
            &result["choices"][0]["message"]
        };
        let output = message["content"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .ok_or(invalid("No text returned by the local model"))?;
        Ok(json!({"operation":r.operation,"provider":r.provider,"model":r.model,"output":output}))
    }
}
pub fn prepare(storage: &Storage, project: &str, args: &Value, mcp: bool) -> CoreResult<Request> {
    let op = args["operation"].as_str().unwrap_or("");
    operation(op)?;
    let r = storage
        .local_routes(project)?
        .into_iter()
        .find(|x| x.operation == op)
        .ok_or(invalid("Configure this operation in MCP & Agents first"))?;
    if mcp && !r.allow_mcp {
        return Err(CoreError::PermissionDenied(
            "Enable MCP use for this local model in Naxios".into(),
        ));
    }
    if !mcp && args["expected"] != json!(r) {
        return Err(invalid("Model changed. Reload settings before sending."));
    }
    let input = args["input"]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 32768)
        .ok_or(invalid("Supply between 1 and 32768 bytes of text"))?;
    Ok(Request {
        route: r,
        input: input.into(),
    })
}
pub fn configure(
    storage: &Storage,
    project: &str,
    action: &str,
    args: &Value,
) -> CoreResult<Value> {
    match action {
        "local_routes" => {}
        "local_save" => {
            let route: LocalRoute = serde_json::from_value(args.clone())
                .map_err(|_| invalid("Invalid local model configuration"))?;
            operation(&route.operation)?;
            endpoint(&route.provider, route.port)?;
            if !valid_model(&route.model) {
                return Err(invalid("Choose a local model"));
            }
            storage.save_local_route(project, &route)?;
        }
        "local_clear" => {
            let op = args["operation"].as_str().unwrap_or("");
            operation(op)?;
            storage.clear_local_route(project, op)?;
        }
        _ => return Err(invalid("Unknown local operation")),
    }
    Ok(json!(storage.local_routes(project)?))
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        thread,
    };
    fn serve(listener: TcpListener, replies: Vec<(&'static str, Value)>) -> thread::JoinHandle<()> {
        thread::spawn(move || {
            for (path, response) in replies {
                let (mut socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut reader = BufReader::new(&socket);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                assert_eq!(line.split_whitespace().nth(1), Some(path));
                let mut n = 0;
                loop {
                    line.clear();
                    assert!(reader.read_line(&mut line).unwrap() > 0);
                    if line == "\r\n" {
                        break;
                    }
                    if let Some(len) = line.to_lowercase().strip_prefix("content-length: ") {
                        n = len.trim().parse().unwrap()
                    }
                }
                if n > 0 {
                    let mut bytes = vec![0; n];
                    reader.read_exact(&mut bytes).unwrap();
                    let body: Value = serde_json::from_slice(&bytes).unwrap();
                    assert_eq!(body["model"], body["messages"][1]["content"]);
                    assert_eq!(body["stream"], false);
                }
                let msg = response.to_string();
                write!(
                    socket,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    msg.len(),
                    msg
                )
                .unwrap();
            }
        })
    }

    #[test]
    fn routes_persist_across_clients_and_all_five_use_selected_models() {
        let db = std::env::temp_dir().join(format!("{}.db", uuid::Uuid::new_v4()));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let ops = ["commit", "classification", "review", "docs", "conflicts"];
        let mut replies = vec![];
        let s = Storage::open(&db).unwrap();
        for (i, op) in ops.iter().enumerate() {
            let provider = if i % 2 == 0 { "ollama" } else { "llama.cpp" };
            configure(&s,"proj-pf","local_save",&json!({"operation":op,"model":op,"provider":provider,"port":port,"allow_mcp":true})).unwrap();
            if provider == "ollama" {
                replies.push(("/api/tags", json!({"models":[{"name":op}]})));
                replies.push(("/api/chat", json!({"message":{"content":op}})));
            } else {
                replies.push(("/v1/models", json!({"data":[{"id":op}]})));
                replies.push((
                    "/v1/chat/completions",
                    json!({"choices":[{"message":{"content":op}}]}),
                ));
            }
        }
        drop(s);
        let worker = serve(listener, replies);
        {
            let server = McpServer::new(Storage::open(&db).unwrap(), "claude-code");
            for op in ops {
                let result = server
                    .call_tool(
                        "claude-code",
                        "run_local_model",
                        &json!({"project_id":"proj-pf","operation":op,"input":op}),
                    )
                    .unwrap();
                assert_eq!(result["output"], op)
            }
            assert_eq!(
                server
                    .call_tool(
                        "claude-code",
                        "list_local_routes",
                        &json!({"project_id":"proj-pf"})
                    )
                    .unwrap()
                    .as_array()
                    .unwrap()
                    .len(),
                5
            );
        }
        worker.join().unwrap();
        std::fs::remove_file(db).unwrap();
    }
    #[test]
    fn missing_local_model_never_sends_prompt_or_replaces_route() {
        let s = Storage::open_in_memory().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let r = json!({"operation":"docs","model":"a","provider":"ollama","port":port,"allow_mcp":false});
        configure(&s, "proj-pf", "local_save", &r).unwrap();
        let args = json!({"operation":"docs","expected":r,"input":"private"});
        assert!(prepare(&s, "proj-pf", &args, true).is_err());
        assert!(prepare(&s, "other", &args, false).is_err());
        assert!(prepare(
            &s,
            "proj-pf",
            &json!({"operation":"docs","input":"wrong"}),
            false
        )
        .is_err());
        let worker = serve(
            listener,
            vec![(
                "/api/tags",
                json!({"models":[{"name":"a","remote_host":"remote"},{"name":"b:cloud"}]}),
            )],
        );
        let err = prepare(&s, "proj-pf", &args, false)
            .unwrap()
            .run()
            .unwrap_err()
            .to_string();
        assert!(err.contains("replacement") && !err.contains("private"));
        worker.join().unwrap();
        assert!(models("ollama", port).is_err());
        assert!(models("other", port).is_err());
        assert!(models("ollama", 80).is_err());
        assert_eq!(json!(s.local_routes("proj-pf").unwrap()), json!([r]));
        configure(&s, "proj-pf", "local_clear", &r).unwrap();
        assert!(s.local_routes("proj-pf").unwrap().is_empty());
    }
}
