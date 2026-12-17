//! Native Ubi model/reducer/view integration; no syntax or compiler builtins.
use crate::Runtime;
use serde_json::Value;
pub use ubi_ui_platform as platform;
use ubi_ui_platform::{Application, Changes, Error, Event, Tree, View};

/// Owns Ubi state and commits reducer/view results transactionally.
pub struct NativeApplication {
    invoke: Box<Invoke>,
    model: Value,
    tree: Tree,
    style: Option<ubi_ui_platform::PreviewStyle>,
    pub view_evaluations: u64,
}
type Invoke = dyn Fn(&str, &[Value]) -> Result<Value, Error>;
impl NativeApplication {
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
        let view = invoke("view", std::slice::from_ref(&model))?;
        let mut view = View::decode(view)?;
        if let Some(style) = &style {
            style.apply(&mut view);
        }
        Ok(Self {
            style,
            invoke: Box::new(invoke),
            model,
            tree: Tree::new(view),
            view_evaluations: 1,
        })
    }
    pub fn model(&self) -> &Value {
        &self.model
    }
    pub fn revision(&self) -> u64 {
        self.tree.revision
    }
}
impl Application for NativeApplication {
    fn preview_style(&self) -> Option<&ubi_ui_platform::PreviewStyle> {
        self.style.as_ref()
    }
    fn view(&self) -> &View {
        self.tree.view()
    }
    fn dispatch(&mut self, event: &Event) -> Result<Changes, Error> {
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
        let next = (self.invoke)("update", &[self.model.clone(), event.value.clone()])?;
        if next == self.model {
            return Ok(Changes::default());
        }
        let view = (self.invoke)("view", std::slice::from_ref(&next))?;
        let mut view = View::decode(view)?;
        if let Some(style) = &self.style {
            style.apply(&mut view);
        }
        let changes = self.tree.reconcile(view);
        self.model = next;
        self.view_evaluations += 1;
        Ok(changes)
    }
}
