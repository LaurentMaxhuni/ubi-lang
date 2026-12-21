use super::{Error, Event, Runtime, Value};
use crate::analyzer::CapabilityKind;
use crate::interpreter::{HostCapability, Value as Argument};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::Path;
use std::rc::Rc;
use std::sync::{mpsc, Arc};
#[path = "native_http.rs"]
mod http;

#[path = "native_store.rs"]
mod store;

pub(super) struct Host {
    http: Option<http::Http>,
    storage: Option<store::Store>,
    files: Option<super::FileAdapter>,
}

impl Host {
    pub fn start(
        database: Option<&Path>,
        origins: &[String],
        timeout: std::time::Duration,
        files: Option<super::FileAdapter>,
    ) -> Result<Self, Error> {
        let http = (!origins.is_empty())
            .then(|| http::Http::new(origins, timeout))
            .transpose()
            .map_err(Error)?;
        let storage = database
            .map(|p| store::Store::open(p, "ui"))
            .transpose()
            .map_err(|e| Error(format!("Cannot open UI storage: {e}")))?;
        Ok(Self {
            http,
            storage,
            files,
        })
    }

    fn call(&self, op: &str, args: &[String]) -> Result<String, ()> {
        match op {
            "httpGet" | "httpRequest" => Ok(self.http.as_ref().ok_or(())?.call(op, args)),
            _ => match &self.files {
                Some(files) => files(op, args),
                None => Ok(self.storage.as_ref().ok_or(())?.call(op, args)),
            },
        }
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
                        CapabilityKind::Http if host.borrow().http.is_some() => (),
                        CapabilityKind::Storage
                            if host.borrow().storage.is_some() || host.borrow().files.is_some() =>
                        {
                            ()
                        }
                        _ => return None,
                    }
                    let service = host.clone();
                    let mut capability =
                        HostCapability::new(kind, move |op, args| service.borrow().call(op, args));
                    if kind == CapabilityKind::Http {
                        let service = host.clone();
                        capability.pair = Some(Box::new(move |calls| {
                            service.borrow().http.as_ref().unwrap().pair(calls)
                        }));
                    }
                    Some(Argument::Capability(Rc::new(capability)))
                }),
            )
            .map_err(|e| Error(e.to_string()))
    }
}

pub(super) struct Worker {
    pub background: bool,
    pub outstanding: usize,
    pub cancel: Option<tokio::sync::watch::Sender<()>>,
    pub send: mpsc::Sender<[Value; 2]>,
    pub results: mpsc::Receiver<Result<Value, Error>>,
    pub busy: bool,
    pub queue: VecDeque<Event>,
}

impl Worker {
    pub fn start(
        runtime: Arc<Runtime>,
        module: String,
        host: Host,
        initial: Option<Value>,
        background: bool,
    ) -> Result<Self, Error> {
        let busy = initial.is_some();
        let cancel = host.http.as_ref().map(|h| h.cancel.clone());
        let (send, jobs) = mpsc::channel::<[Value; 2]>();
        let (done, results) = mpsc::channel();
        std::thread::Builder::new()
            .name("ubi-ui-update".into())
            .spawn(move || {
                let host = Rc::new(RefCell::new(host));
                if let Some(model) = initial {
                    let result = Host::invoke(&host, &runtime, &module, "onStart", &[model]);
                    if done.send(result).is_err() {
                        return;
                    }
                }
                for args in jobs {
                    let result = Host::invoke(
                        &host,
                        &runtime,
                        &module,
                        if background { "background" } else { "update" },
                        &args,
                    );
                    if done.send(result).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| Error(e.to_string()))?;
        Ok(Self {
            cancel,
            send,
            results,
            busy,
            background,
            outstanding: usize::from(busy),
            queue: VecDeque::new(),
        })
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(cancel) = &self.cancel {
            let _ = cancel.send(());
        }
    }
}
