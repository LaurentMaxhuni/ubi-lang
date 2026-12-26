use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::ffi::CString;
use ubi_ui_core::{Kind, Length, View};

const LIMIT: usize = 4 * 1024 * 1024;
type Error = Box<dyn std::error::Error>;
#[derive(Default)]
pub struct Screen {
    model: Value,
    view: Option<View>,
    visible: BTreeSet<String>,
    route: Option<String>,
    history: Vec<String>,
    modal: Option<String>,
    #[allow(dead_code)]
    reply: CString,
}

impl Screen {
    fn event(&self, event: &Value) -> Result<Value, Error> {
        let key = event["key"].as_str().ok_or("Missing control key")?;
        let view = self.view.as_ref().ok_or("Screen not initialized")?;
        let n = view
            .nodes
            .get(key)
            .filter(|n| self.visible.contains(key) && !n.disabled && !n.busy)
            .ok_or("Control unavailable")?;
        let value = &event["value"];
        let (tag, binding, arg) = match event["tag"].as_str() {
            Some("Activate") => ("Activate", &n.activate, None),
            Some("Dismiss") if n.open => ("Activate", &n.dismiss, None),
            Some("Input") if !n.read_only && value.is_string() => {
                ("Input", &n.input, Some(value.clone()))
            }
            Some("Toggle") if value.is_boolean() => ("Toggle", &n.toggle, Some(value.clone())),
            Some("Route") if n.kind == Kind::Tab && self.route.as_deref() == Some(key) => {
                let group = view
                    .nodes
                    .get(&n.group)
                    .filter(|g| {
                        g.role == "navigation"
                            && !g.disabled
                            && !g.busy
                            && !g.read_only
                            && self.visible.contains(&n.group)
                    })
                    .ok_or("Unavailable route")?;
                let param = value
                    .as_str()
                    .filter(|s| {
                        !s.is_empty()
                            && s.len() <= 128
                            && s.bytes()
                                .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
                    })
                    .ok_or("Invalid route parameter")?;
                ("Input", &group.input, Some(json!(param)))
            }
            Some("Select") if n.kind == Kind::Slider => {
                let v = value
                    .as_i64()
                    .filter(|v| (0..=100).contains(v))
                    .ok_or("Invalid slider value")?;
                ("Select", &n.change, Some(json!(v.to_string())))
            }
            Some("Select") => ("Select", &n.change, Some(json!(n.option))),
            _ => return Err("Invalid event".into()),
        };
        let mut values = vec![binding.clone().ok_or("Unregistered control event")?];
        values.extend(arg);
        Ok(json!({"tag":tag, "values":values}))
    }

    fn snapshot(&mut self, model: Value, raw: Value) -> Result<CString, Error> {
        let view = View::decode(raw)?;
        let mut visible = BTreeSet::new();
        let mut pending = vec![(view.root.as_str(), None)];
        let mut owners = std::collections::BTreeMap::new();
        let mut modal = None;
        let mut nodes = serde_json::Map::new();
        while let Some((key, mut owner)) = pending.pop() {
            let n = &view.nodes[key];
            if (n.kind == Kind::Overlay && !n.open) || n.disclosure == Some(false) {
                continue;
            }
            if n.kind == Kind::Overlay
                && n.dismiss.is_some()
                && matches!(
                    n.semantic_role(),
                    "dialog" | "alertdialog" | "listbox" | "menu"
                )
            {
                owner = Some(key);
                modal = owner;
            }
            owners.insert(key, owner);
            visible.insert(key.to_owned());
            let children: Vec<_> = n
                .children
                .iter()
                .enumerate()
                .filter(|(i, _)| {
                    n.selected_child_index()
                        .map_or(true, |selected| selected == *i)
                })
                .map(|(_, child)| child.as_str())
                .collect();
            pending.extend(children.iter().rev().map(|child| (*child, owner)));
            nodes.insert(
                key.to_owned(),
                json!({
                    "kind":format!("{:?}",n.kind), "children":children,
                    "text":n.content,"label":n.label,"value":n.value,"checked":n.checked,
                    "disabled":n.disabled || n.busy,"readOnly":n.read_only,"progress":n.progress,
                    "caption":n.input_caption,"padding":n.style.padding,"gap":n.style.gap,
                    "size":n.style.font_size,"columns":n.style.columns,"variant":n.variant,
                    "collapse":n.style.collapse_at, "minWidth":n.style.min_width,
                    "width":match n.style.width {Length::Px(x)=>Some(x), _=>None},
                    "percent":match n.style.width {Length::Percent(x)=>Some(x), _=>None},
                    "maxWidth":n.style.max_width, "grow":n.style.grow, "center":n.style.center,
                    "role":n.semantic_role(), "expanded":n.expanded, "busy":n.busy,
                    "tone":n.tone,"opacity":n.opacity,"pressed":n.pressed,
                    "activate":n.activate.is_some(),"toggle":n.toggle.is_some(),
                    "select":n.change.is_some(),"dismiss":n.dismiss.is_some()
                }),
            );
        }
        // Only tab groups explicitly marked as navigation contribute to Back.
        let routes: Vec<_> = view
            .order
            .iter()
            .filter(|k| {
                let n = &view.nodes[*k];
                n.kind == Kind::Tab
                    && visible.contains(*k)
                    && !n.disabled
                    && !n.busy
                    && view
                        .nodes
                        .get(&n.group)
                        .is_some_and(|group| group.role == "navigation")
            })
            .collect();
        let route = routes
            .iter()
            .copied()
            .find(|k| view.nodes[*k].checked)
            .cloned();
        let mut history = self.history.clone();
        history.retain(|key| routes.contains(&key));
        if route != self.route {
            if let Some(index) = history.iter().position(|key| Some(key) == route.as_ref()) {
                history.truncate(index);
            } else if let Some(prev) = self.route.as_ref().or_else(|| routes.first().copied()) {
                if routes.contains(&prev) && Some(prev) != route.as_ref() {
                    history.push(prev.clone());
                }
            }
        }
        if modal.is_some() {
            visible.retain(|key| owners[key.as_str()] == modal);
        }
        let data = serde_json::to_vec(&json!({
            "modal":modal, "back":history.last(), "route":route,
            "root":view.root, "dark":view.nodes[&view.root].theme.as_deref()==Some("Dark"), "nodes":nodes
        }))?;
        if data.len() > LIMIT {
            return Err("View exceeds 4 MiB".into());
        }
        let reply = CString::new(data)?;
        self.model = model;
        self.history = history;
        self.route = route;
        self.modal = modal.map(str::to_owned);
        self.view = Some(view);
        self.visible = visible;
        Ok(reply)
    }
}
