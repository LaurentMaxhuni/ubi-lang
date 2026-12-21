use reqwest::{redirect::Policy, Client, Url};
use serde_json::{json, Value};
use std::{collections::BTreeMap, time::Duration};

const LIMIT: usize = 4 * 1024 * 1024;

pub(super) struct Http {
    runtime: tokio::runtime::Runtime,
    client: Client,
    origins: Vec<String>,
    timeout: Duration,
    pub cancel: tokio::sync::watch::Sender<()>,
}

impl Http {
    pub fn new(origins: &[String], timeout: Duration) -> Result<Self, String> {
        let mut allowed = Vec::new();
        for raw in origins {
            let url = Url::parse(raw).map_err(|_| "Invalid HTTP origin")?;
            let origin = url.origin().ascii_serialization();
            if !matches!(url.scheme(), "http" | "https") || url.as_str() != format!("{origin}/") {
                return Err("Expected an HTTP(S) origin without path or credentials".into());
            }
            allowed.push(origin);
        }
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let client = Client::builder()
            .redirect(Policy::none())
            .no_proxy()
            .timeout(timeout)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            runtime,
            client,
            origins: allowed,
            timeout,
            cancel: tokio::sync::watch::channel(()).0,
        })
    }

    pub fn call(&self, op: &str, args: &[String]) -> String {
        self.runtime.block_on(self.execute(op, args))
    }
    pub fn pair(&self, [(a, x), (b, y)]: [(&str, &[String]); 2]) -> [String; 2] {
        self.runtime.block_on(async {
            let (first, second) = tokio::join!(self.execute(a, x), self.execute(b, y));
            [first, second]
        })
    }
    async fn execute(&self, op: &str, args: &[String]) -> String {
        let mut cancel = self.cancel.subscribe();
        let result = {
            tokio::select! {
                _ = cancel.changed() => Err("cancelled"),
                result = self.request(op,args) => result,
            }
        };
        match result {
            Ok(value) => json!({"tag":"Ok","values":[value]}),
            Err("cancelled") => {
                json!({"tag":"Err","values":[{"tag":"Cancelled","values":["Request cancelled"]}]})
            }
            Err(message) => json!({"tag":"Err","values":[{"tag":"Failure","values":[message]}]}),
        }
        .to_string()
    }

    async fn request(&self, op: &str, args: &[String]) -> Result<Value, &'static str> {
        let (method, address, fields, body) = match (op, args) {
            ("httpGet", [url]) => ("GET", url, "{}", ""),
            ("httpRequest", [method, url, fields, body]) => {
                (method.as_str(), url, fields.as_str(), body.as_str())
            }
            _ => return Err("Invalid HTTP arguments"),
        };
        let url = Url::parse(address).map_err(|_| "Invalid URL")?;
        if !matches!(url.scheme(), "http" | "https")
            || !self.origins.contains(&url.origin().ascii_serialization())
            || !url.username().is_empty()
            || url.password().is_some()
            || !matches!(
                method,
                "GET" | "HEAD" | "POST" | "PUT" | "PATCH" | "DELETE" | "OPTIONS" | "WS"
            )
        {
            return Err("HTTP destination or method denied");
        }
        if fields.len() > 65536
            || body.len() > LIMIT
            || (!body.is_empty() && matches!(method, "GET" | "HEAD"))
        {
            return Err("Invalid HTTP body or header size");
        }
        if method == "WS" {
            if fields != "{}" {
                return Err("Unexpected WebSocket headers");
            }
            return tokio::time::timeout(self.timeout, exchange(url, body))
                .await
                .map_err(|_| "WebSocket timeout")?;
        }
        let headers: BTreeMap<String, String> =
            serde_json::from_str(fields).map_err(|_| "Invalid HTTP headers")?;
        let mut request = self
            .client
            .request(method.parse().map_err(|_| "Invalid method")?, url);
        for (name, value) in headers {
            let key = name.to_ascii_lowercase();
            if matches!(
                key.as_str(),
                "host"
                    | "cookie"
                    | "cookie2"
                    | "content-length"
                    | "transfer-encoding"
                    | "connection"
                    | "upgrade"
                    | "expect"
                    | "trailer"
                    | "te"
                    | "origin"
                    | "referer"
                    | "forwarded"
                    | "via"
            ) || ["proxy-", "sec-", "x-forwarded-"]
                .iter()
                .any(|prefix| key.starts_with(prefix))
            {
                return Err("Invalid HTTP header");
            }
            request = request.header(name, value);
        }
        if !body.is_empty() {
            request = request.body(body.to_owned());
        }
        let mut response = request.send().await.map_err(|_| "HTTP request failed")?;
        let status = response.status().as_u16();
        if matches!(status, 301 | 302 | 303 | 307 | 308)
            && response.headers().contains_key("location")
        {
            return Err("HTTP redirect denied");
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| "HTTP response failed")? {
            if bytes.len() + chunk.len() > LIMIT {
                return Err("HTTP response too large");
            }
            bytes.extend_from_slice(&chunk);
        }
        let text = String::from_utf8_lossy(&bytes);
        if op == "httpGet" {
            return Ok(json!(text));
        }
        let headers: BTreeMap<_, _> = response
            .headers()
            .iter()
            .filter(|(key, _)| *key != "set-cookie")
            .map(|(key, value)| (key.as_str(), value.to_str().unwrap_or_default()))
            .collect();
        Ok(json!([status, json!(headers).to_string(), text]))
    }
}

async fn exchange(mut url: Url, body: &str) -> Result<Value, &'static str> {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::{
        client_async_tls_with_config,
        tungstenite::{protocol::WebSocketConfig, Message},
    };
    let address = (
        url.host_str().ok_or("Missing host")?,
        url.port_or_known_default().ok_or("Missing port")?,
    );
    let tcp = tokio::net::TcpStream::connect(address)
        .await
        .map_err(|_| "WebSocket connection failed")?;
    url.set_scheme(if url.scheme() == "https" { "wss" } else { "ws" })
        .map_err(|_| "Invalid scheme")?;
    let config = WebSocketConfig::default()
        .max_message_size(Some(LIMIT))
        .max_frame_size(Some(LIMIT));
    let (mut socket, _) = client_async_tls_with_config(url.as_str(), tcp, Some(config), None)
        .await
        .map_err(|_| "WebSocket upgrade failed")?;
    socket
        .send(Message::Text(body.to_owned().into()))
        .await
        .map_err(|_| "WebSocket send failed")?;
    while let Some(Ok(frame)) = socket.next().await {
        match frame {
            Message::Text(reply) => {
                let _ = socket.close(None).await;
                return Ok(json!([101, "{}", reply.as_str()]));
            }
            Message::Ping(_) | Message::Pong(_) => continue,
            _ => break,
        }
    }
    Err("Expected a WebSocket text response")
}

#[test]
fn socket_exchange_obeys_the_origin_grant() {
    use tokio_tungstenite::tungstenite::accept;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let client = Http::new(std::slice::from_ref(&origin), Duration::from_secs(3)).unwrap();
    let server = std::thread::spawn(move || {
        let mut socket = accept(listener.accept().unwrap().0).unwrap();
        let value = socket.read().unwrap();
        socket.send(value).unwrap();
    });
    let call = |url| {
        serde_json::from_str::<Value>(
            &client.call("httpRequest", &["WS".into(), url, "{}".into(), "λ".into()]),
        )
        .unwrap()
    };
    assert_eq!(call("http://example.invalid".into())["tag"], "Err");
    assert_eq!(call(origin)["values"][0][2], "λ");
    server.join().unwrap();
}
