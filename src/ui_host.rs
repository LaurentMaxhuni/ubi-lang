use super::{Error, Event, Runtime, Value};
use crate::analyzer::CapabilityKind;
use crate::interpreter::{HostCapability, Value as Argument};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::rc::Rc;
use std::sync::{mpsc, Arc};
#[path = "native_http.rs"]
mod http;

const SCRIPT: &str = concat!(
    include_str!("host_runtime.js"),
    "\n",
    include_str!("../std/storage/sqlite.mjs"),
    "\n",
    include_str!("ui_host.mjs")
);

pub(super) struct Host {
    child: Child,
    output: BufReader<ChildStdout>,
    http: Option<http::Http>,
    legacy_https: bool,
    storage: bool,
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Host {
    pub fn start(database: Option<&Path>, origins: &[String]) -> Result<Self, Error> {
        let legacy_https = origins.iter().any(|o| o.starts_with("https://"));
        let http = (!origins.is_empty() && !legacy_https).then(|| http::Http::new(origins)).transpose().map_err(Error)?;
        let mut child = Command::new("node")
            .args(["--input-type=module", "--eval", SCRIPT, "--"])
            .arg(database.unwrap_or(Path::new("")))
            .args(origins)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| Error(format!("Cannot start UI services: {e}")))?;
        let mut host = Self {
            output: BufReader::new(child.stdout.take().unwrap()),
            child,
            http,
            legacy_https,
            storage: database.is_some(),
        };
        if host.line().as_deref() != Ok("ready\n") {
            return Err("Cannot start UI services. Check Node.js, --allow-origin and --db".into());
        }
        Ok(host)
    }

    fn line(&mut self) -> Result<String, ()> {
        let mut text = String::new();
        self.output
            .by_ref()
            .take(32 * 1024 * 1024)
            .read_line(&mut text)
            .map_err(|_| ())?;
        if !text.ends_with('\n') {
            return Err(());
        }
        Ok(text)
    }

    fn call(&mut self, op: &str, args: &[String]) -> Result<String, ()> {
        if let Some(client) = &self.http {
            if matches!(op, "httpGet" | "httpRequest") {
                return Ok(client.call(op, args));
            }
        }
        let input = self.child.stdin.as_mut().ok_or(())?;
        let request = serde_json::to_string(&(op, args)).map_err(|_| ())?;
        writeln!(input, "{request}").map_err(|_| ())?;
        input.flush().map_err(|_| ())?;
        self.line()
    }

    pub fn invoke(
        host: &Rc<RefCell<Self>>,
        runtime: &Runtime,
        module: &str,
        name: &str,
        args: &[Value],
    ) -> Result<Value, Error> {
        runtime
            .invoke_bound(
                module,
                name,
                args,
                Some(&|kind| {
                    match kind {
                        CapabilityKind::Http if host.borrow().http.is_some() || host.borrow().legacy_https => (),
                        CapabilityKind::Storage if host.borrow().storage => (),
                        _ => return None,
                    }
                    let host = host.clone();
                    Some(Argument::Capability(Rc::new(HostCapability::new(
                        kind,
                        move |op, args| host.borrow_mut().call(op, args),
                    ))))
                }),
            )
            .map_err(|e| Error(e.to_string()))
    }
}

pub(super) struct Worker {
    pub send: mpsc::Sender<[Value; 2]>,
    pub results: mpsc::Receiver<Result<Value, Error>>,
    pub busy: bool,
    pub queue: VecDeque<Event>,
}

impl Worker {
    pub fn start(runtime: Arc<Runtime>, module: String, host: Host) -> Result<Self, Error> {
        let (send, jobs) = mpsc::channel::<[Value; 2]>();
        let (done, results) = mpsc::channel();
        std::thread::Builder::new()
            .name("ubi-ui-update".into())
            .spawn(move || {
                let host = Rc::new(RefCell::new(host));
                for args in jobs {
                    let result = Host::invoke(&host, &runtime, &module, "update", &args);
                    if done.send(result).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| Error(e.to_string()))?;
        Ok(Self {
            send,
            results,
            busy: false,
            queue: VecDeque::new(),
        })
    }
}
