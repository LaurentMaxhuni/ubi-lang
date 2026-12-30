//! Native Ubi model/reducer/view integration; no syntax or compiler builtins.
use crate::Runtime;
use serde_json::Value;
pub use ubi_ui_platform as platform;
use ubi_ui_platform::{Application, Changes, Error, Event, Tree, View};
#[path = "ui_launch.rs"]
pub mod launch;
#[path = "ui_host.rs"]
mod services;
pub type FileAdapter = Box<dyn Fn(&str, &[String]) -> Result<String, ()> + Send>;

/// Run an effectful Ubi export synchronously without a window. Useful for
/// testing and measuring the same service calls as a native screen.
pub struct NativeSession {
    runtime: Runtime,
    host: std::rc::Rc<std::cell::RefCell<services::Host>>,
}

impl NativeSession {
    pub fn new(
        runtime: Runtime,
        database: Option<&std::path::Path>,
        origins: &[String],
    ) -> Result<Self, Error> {
        let host =
            services::Host::start(database, origins, std::time::Duration::from_secs(10), None)?;
        Ok(Self {
            runtime,
            host: std::rc::Rc::new(std::cell::RefCell::new(host)),
        })
    }
    pub fn invoke(&self, module: &str, name: &str, args: &[Value]) -> Result<Value, Error> {
        services::Host::invoke(&self.host, &self.runtime, module, name, args)
    }
}

/// Owns Ubi state and commits reducer/view results transactionally.
pub struct NativeApplication {
    invoke: Box<Invoke>,
    reload: Option<(String, std::sync::mpsc::Receiver<Runtime>)>,
    worker: Option<services::Worker>,
    model: Value,
    tree: Tree,
    state_file: Option<std::path::PathBuf>,
    style: Option<ubi_ui_platform::PreviewStyle>,
    pub view_evaluations: u64,
}
type Invoke = dyn Fn(&str, &[Value]) -> Result<Value, Error>;
impl NativeApplication {
    /// Grant only the selected services to init and update. View stays pure.
    pub fn with_services(
        runtime: Runtime,
        module: String,
        style: Option<ubi_ui_platform::PreviewStyle>,
        database: Option<&std::path::Path>,
        origins: &[String],
    ) -> Result<Self, Error> {
        Self::with_timeout(
            runtime,
            module,
            style,
            database,
            origins,
            std::time::Duration::from_secs(10),
        )
    }
    pub fn with_timeout(
        runtime: Runtime,
        module: String,
        style: Option<ubi_ui_platform::PreviewStyle>,
        database: Option<&std::path::Path>,
        origins: &[String],
        timeout: std::time::Duration,
    ) -> Result<Self, Error> {
        Self::with_io(runtime, module, style, database, origins, timeout, None)
    }
    pub fn with_io(
        runtime: Runtime,
        module: String,
        style: Option<ubi_ui_platform::PreviewStyle>,
        database: Option<&std::path::Path>,
        origins: &[String],
        timeout: std::time::Duration,
        files: Option<FileAdapter>,
    ) -> Result<Self, Error> {
        use std::{cell::RefCell, rc::Rc, sync::Arc};
        if database.is_some() && files.is_some() {
            return Err("Use either --db or explicit file grants".into());
        }
        let storage = database.is_some() || files.is_some();
        let (load, background) = runtime
            .ui_grants(&module, !origins.is_empty(), storage)
            .map_err(|e| Error(e.to_string()))?;
        if !storage && origins.is_empty() && !load && !background {
            return Self::new_styled(runtime, module, style);
        }
        let runtime = Arc::new(runtime);
        let host = Rc::new(RefCell::new(services::Host::start(
            database, origins, timeout, files,
        )?));
        let model = services::Host::invoke(&host, &runtime, &module, "init", &[])?;
        let host = Rc::into_inner(host)
            .ok_or("UI host escaped initialization")?
            .into_inner();
        let worker = services::Worker::start(
            runtime.clone(),
            module.clone(),
            host,
            load.then(|| model.clone()),
            background,
        )?;
        let mut app = Self::from_model(
            model,
            Box::new(move |name, args| {
                runtime
                    .invoke(&module, name, args)
                    .map_err(|e| Error(e.to_string()))
            }),
            style,
        )?;
        app.worker = Some(worker);
        Ok(app)
    }
    pub fn new(runtime: Runtime, module: impl Into<String>) -> Result<Self, Error> {
        Self::new_styled(runtime, module, None)
    }
    pub fn new_styled(
        runtime: Runtime,
        module: impl Into<String>,
        style: Option<ubi_ui_platform::PreviewStyle>,
    ) -> Result<Self, Error> {
        let module = module.into();
        Self::from_exports(
            move |name, args| {
                runtime
                    .invoke(&module, name, args)
                    .map_err(|e| Error(e.to_string()))
            },
            style,
        )
    }

    /// Use compiled exports with the same event checks and transactional tree.
    pub fn from_exports(
        invoke: impl Fn(&str, &[Value]) -> Result<Value, Error> + 'static,
        style: Option<ubi_ui_platform::PreviewStyle>,
    ) -> Result<Self, Error> {
        let model = invoke("init", &[])?;
        Self::from_model(model, Box::new(invoke), style)
    }
    fn from_model(
        model: Value,
        invoke: Box<Invoke>,
        style: Option<ubi_ui_platform::PreviewStyle>,
    ) -> Result<Self, Error> {
        let view = invoke("view", std::slice::from_ref(&model))?;
        let mut view = View::decode(view)?;
        if let Some(style) = &style {
            style.apply(&mut view);
        }
        Ok(Self {
            reload: None,
            state_file: None,
            style,
            invoke,
            worker: None,
            model,
            tree: Tree::new(view),
            view_evaluations: 1,
        })
    }
    /// Development only. The watcher supplies checked runtimes, never UI state.
    pub fn watch(
        &mut self,
        module: String,
        updates: std::sync::mpsc::Receiver<Runtime>,
    ) -> Result<(), Error> {
        if self.worker.is_some() || self.state_file.is_some() {
            return Err(
                "Hot reload requires a pure UI without background services or a state file".into(),
            );
        }
        self.reload = Some((module, updates));
        Ok(())
    }

    fn replace_runtime(&mut self, runtime: Runtime, module: String) -> Result<Changes, Error> {
        if runtime
            .ui_grants(&module, false, false)
            .map_err(|e| Error(e.to_string()))?
            != (false, false)
        {
            return Err("Cannot enable background services during reload".into());
        }
        let invoke: Box<Invoke> = Box::new(move |name, args| {
            runtime
                .invoke(&module, name, args)
                .map_err(|e| Error(e.to_string()))
        });
        let mut view = View::decode(invoke("view", std::slice::from_ref(&self.model))?)?;
        if let Some(style) = &self.style {
            style.apply(&mut view);
        }
        self.invoke = invoke;
        self.view_evaluations += 1;
        Ok(self.tree.reconcile(view))
    }

    /// Load only after the generated reducer and view have validated the model.
    pub fn with_state_file(mut self, path: std::path::PathBuf) -> Result<Self, Error> {
        match std::fs::File::open(&path) {
            Ok(file) => {
                use std::io::Read;
                let mut bytes = Vec::new();
                file.take(4194305)
                    .read_to_end(&mut bytes)
                    .map_err(|e| Error(e.to_string()))?;
                if bytes.len() > 4194304 {
                    return Err("State exceeds 4 MiB".into());
                }
                let model = serde_json::from_slice(&bytes).map_err(|e| Error(e.to_string()))?;
                let mut view = View::decode((self.invoke)("view", std::slice::from_ref(&model))?)?;
                if let Some(style) = &self.style {
                    style.apply(&mut view);
                }
                self.tree = Tree::new(view);
                self.model = model;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(Error(e.to_string())),
        }
        self.state_file = Some(path);
        Ok(self)
    }
    /// Wait for one worker result in a headless host. Window event loops use poll.
    pub fn wait_for_update(&mut self) -> Result<Changes, Error> {
        self.receive(true)
    }
    fn receive(&mut self, wait: bool) -> Result<Changes, Error> {
        let Some(worker) = self.worker.as_mut() else {
            return Ok(Changes::default());
        };
        if !worker.busy {
            return match worker.queue.pop_front() {
                Some(event) => self.start_event(&event),
                None => Ok(Changes::default()),
            };
        }
        let result = if wait {
            worker
                .results
                .recv()
                .map_err(|_| std::sync::mpsc::TryRecvError::Disconnected)
        } else {
            worker.results.try_recv()
        };
        match result {
            Err(std::sync::mpsc::TryRecvError::Empty) => Ok(Changes::default()),
            Err(_) => {
                worker.busy = false;
                worker.queue.clear();
                Err("UI worker stopped".into())
            }
            Ok(next) => {
                if worker.background {
                    worker.outstanding -= 1;
                    worker.busy = worker.outstanding > 0;
                    let merged = (self.invoke)("onComplete", &[self.model.clone(), next?])?;
                    return self.commit(merged);
                }
                worker.busy = false;
                self.commit(next?)
            }
        }
    }
    pub fn model(&self) -> &Value {
        &self.model
    }
    pub fn revision(&self) -> u64 {
        self.tree.revision
    }
}
impl Application for NativeApplication {
    fn cancel_requests(&self) {
        if let Some(cancel) = self.worker.as_ref().and_then(|w| w.cancel.as_ref()) {
            let _ = cancel.send(());
        }
    }
    fn pending(&self) -> bool {
        self.worker
            .as_ref()
            .is_some_and(|w| w.busy || !w.queue.is_empty())
    }
    fn poll_interval_ms(&self) -> Option<u64> {
        if self.reload.is_some() {
            Some(100)
        } else {
            self.pending().then_some(8)
        }
    }
    fn poll(&mut self) -> Result<Changes, Error> {
        if let Some((module, updates)) = &self.reload {
            if let Ok(runtime) = updates.try_recv() {
                match self.replace_runtime(runtime, module.clone()) {
                    Ok(changes) => {
                        crate::terminal::report_done("Ubi desktop reloaded", "Reloaded");
                        return Ok(changes);
                    }
                    Err(error) => crate::terminal::report_failed(
                        &format!("Reload rejected, keeping current screen: {error}"),
                        &format!("{error}\n  Keeping the current screen."),
                    ),
                }
            }
        }
        self.receive(false)
    }
    fn preview_style(&self) -> Option<&ubi_ui_platform::PreviewStyle> {
        self.style.as_ref()
    }
    fn view(&self) -> &View {
        self.tree.view()
    }
    fn dispatch(&mut self, event: &Event) -> Result<Changes, Error> {
        if let Some(worker) = &mut self.worker {
            if !worker.background && (worker.busy || !worker.queue.is_empty()) {
                if worker.queue.len() >= 128 {
                    return Err("UI event queue full".into());
                }
                worker.queue.push_back(event.clone());
                return Ok(Changes::default());
            }
        }
        self.start_event(event)
    }
}
impl NativeApplication {
    fn start_event(&mut self, event: &Event) -> Result<Changes, Error> {
        // Events must correspond to an enabled node's registered message. The
        // runtime independently validates every payload against the Ubi type.
        let node = self
            .view()
            .nodes
            .get(&event.key)
            .ok_or("event target unmounted")?;
        if node.disabled || node.busy {
            return Err("event target disabled".into());
        }
        let tag = event
            .value
            .get("tag")
            .and_then(Value::as_str)
            .ok_or("invalid event envelope")?;
        let values = event
            .value
            .get("values")
            .and_then(Value::as_array)
            .ok_or("invalid event payload")?;
        if node.read_only && tag == "Input" {
            return Err("event target read-only".into());
        }
        let matches_binding = |binding: &Option<Value>| {
            binding
                .as_ref()
                .is_some_and(|message| values.first() == Some(message))
        };
        let registered = match tag {
            "Activate" => [
                &node.activate,
                &node.dismiss,
                &node.open_request,
                &node.advance,
            ]
            .into_iter()
            .any(matches_binding),
            "Input" => matches_binding(&node.input),
            "Toggle" => matches_binding(&node.toggle),
            "Select" => matches_binding(&node.change),
            _ => return Err("unsupported native event".into()),
        };
        if !registered {
            return Err("event message does not match binding".into());
        }
        let args = [self.model.clone(), event.value.clone()];
        if self.worker.as_ref().is_some_and(|w| w.background) {
            if self.worker.as_ref().unwrap().outstanding >= 32 {
                return Err("Background task queue full".into());
            }
            let next = (self.invoke)("update", &args)?;
            let changes = self.commit(next)?;
            let worker = self.worker.as_mut().unwrap();
            worker
                .send
                .send([self.model.clone(), event.value.clone()])
                .map_err(|_| Error("UI worker stopped".into()))?;
            worker.outstanding += 1;
            worker.busy = true;
            return Ok(changes);
        }
        if let Some(worker) = &mut self.worker {
            worker
                .send
                .send(args)
                .map_err(|_| Error("UI worker stopped".into()))?;
            worker.busy = true;
            return Ok(Changes::default());
        }
        let next = (self.invoke)("update", &args)?;
        self.commit(next)
    }
    fn commit(&mut self, next: Value) -> Result<Changes, Error> {
        if next == self.model {
            return Ok(Changes::default());
        }
        let view = (self.invoke)("view", std::slice::from_ref(&next))?;
        let mut view = View::decode(view)?;
        if let Some(style) = &self.style {
            style.apply(&mut view);
        }
        if let Some(path) = &self.state_file {
            use std::io::Write;
            let bytes = serde_json::to_vec(&next).map_err(|e| Error(e.to_string()))?;
            if bytes.len() > 4194304 {
                return Err("State exceeds 4 MiB".into());
            }
            let temp = path.with_extension(format!("{}.tmp", std::process::id()));
            let mut options = std::fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
            let mut file = options.open(&temp).map_err(|e| Error(e.to_string()))?;
            let write = file.write_all(&bytes).and_then(|_| file.sync_all());
            drop(file);
            if let Err(e) = write.and_then(|_| std::fs::rename(&temp, path)) {
                let _ = std::fs::remove_file(temp);
                return Err(Error(e.to_string()));
            }
        }
        let changes = self.tree.reconcile(view);
        self.model = next;
        self.view_evaluations += 1;
        Ok(changes)
    }
}
