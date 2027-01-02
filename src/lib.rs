//! Single-document Web API host. Each instance owns its JS context, DOM and task queue.
#![forbid(unsafe_code)]
use boa_engine::{
    Context, JsArgs, JsData, JsError, JsNativeError, JsObject, JsResult, JsString, JsSymbol,
    JsValue, NativeFunction, js_string,
    object::{
        FunctionObjectBuilder,
        builtins::{JsArray, JsFunction, JsPromise, JsProxy, JsUint8Array},
    },
    property::PropertyDescriptor,
};
use boa_gc::{Finalize, Trace};
use dom_query::{Document, Matcher, NodeData, NodeId, NodeRef};
use serde::Serialize;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap},
    rc::Rc,
};
use url::Url;
use waypoint_js::{Engine, Limits, MAX_SOURCE};
pub use waypoint_js::{Message, Report};
mod attributes;
mod bindings;
mod cache;
mod collections;
mod dom;
mod events;
mod fetch;
mod forms;
pub mod network;
mod observer;
mod policy;
mod shadow;
pub mod socket;
mod sw;
mod tasks;
mod urls;
mod web;
mod ws;
mod xhr;
use bindings::*;
pub use fetch::Resource;
pub use tasks::Run;
const MAX_NODES: usize = 100_000;
const TASK_HOOK: &str = "__waypoint_run_pending_task";
struct Page {
    doc: Document,
    shadow: shadow::Trees,
    sw: sw::Service,
    base: Url,
    navigation: RefCell<Option<String>>,
    visible_cookies: RefCell<Vec<(String, String)>>,
    document_writes: RefCell<Vec<String>>,
    wrappers: RefCell<HashMap<NodeId, JsObject>>,
    prototypes: RefCell<HashMap<&'static str, JsObject>>,
    facades: RefCell<HashMap<(NodeId, &'static str), JsObject>>,
    revision: Cell<u64>,
    clicking: RefCell<Vec<NodeId>>,
    controls: RefCell<HashMap<NodeId, forms::State>>,
    ready: Cell<&'static str>,
    active: Cell<Option<NodeId>>,
    current: Cell<Option<NodeId>>,
    listeners: RefCell<Vec<events::Listener>>,
    observers: RefCell<Vec<observer::Subscription>>,
    observer_queued: Cell<bool>,
    clock: Cell<u64>,
    next_id: Cell<u32>,
    tasks: RefCell<BTreeMap<(u64, u32), tasks::Task>>,
    active_interval: Cell<Option<u32>>,
    pending: RefCell<Option<tasks::Action>>,
    resources: RefCell<HashMap<Url, Resource>>,
    network: RefCell<Option<network::Exchange>>,
    sockets: RefCell<Option<socket::Exchange>>,
    errors: RefCell<Vec<String>>,
    depth: Cell<u32>,
}
fn page(c: &Context) -> Rc<Page> {
    c.get_data::<Rc<Page>>().expect("runtime installed").clone()
}
impl Page {
    fn new(doc: Document, base: Url) -> Self {
        Self {
            doc,
            shadow: shadow::Trees::default(),
            sw: sw::Service::default(),
            base: base.clone(),
            navigation: RefCell::default(),
            visible_cookies: RefCell::default(),
            document_writes: RefCell::default(),
            wrappers: RefCell::default(),
            prototypes: RefCell::default(),
            facades: RefCell::default(),
            revision: Cell::new(1),
            clicking: RefCell::default(),
            controls: RefCell::default(),
            ready: Cell::new("loading"),
            active: Cell::new(None),
            current: Cell::new(None),
            listeners: RefCell::default(),
            observers: RefCell::default(),
            observer_queued: Cell::new(false),
            clock: Cell::new(0),
            next_id: Cell::new(1),
            tasks: RefCell::default(),
            active_interval: Cell::new(None),
            pending: RefCell::default(),
            resources: RefCell::default(),
            network: RefCell::new(Some(network::Network::new(base.clone()).transport())),
            sockets: RefCell::new(Some(socket::Sockets::new(base.clone()).transport())),
            errors: RefCell::default(),
            depth: Cell::new(0),
        }
    }
    fn node(&self, id: NodeId) -> NodeRef<'_> {
        self.doc.tree.get(&id).expect("stable node ID")
    }
    fn root(&self) -> NodeId {
        self.doc.root().id
    }
    fn proto(&self, name: &str) -> JsObject {
        self.prototypes.borrow()[name].clone()
    }
    fn record(&self, e: impl ToString) {
        if self.errors.borrow().len() < 128 {
            self.errors.borrow_mut().push(e.to_string())
        }
    }
    fn base_uri(&self) -> Url {
        self.doc
            .select("base[href]")
            .attr("href")
            .and_then(|s| self.base.join(&s).ok())
            .unwrap_or_else(|| self.base.clone())
    }
    fn resolve(&self, spec: &str) -> Result<Url, String> {
        let mut url = self.base_uri().join(spec).map_err(|e| e.to_string())?;
        url.set_fragment(None);
        if url.origin() != self.base.origin()
            || url.password().is_some()
            || !url.username().is_empty()
        {
            return Err("Only same-origin requests without credentials are accepted".into());
        }
        Ok(url)
    }
}
fn script_source(p: &Page, url: &Url, json: bool) -> Result<String, String> {
    if !matches!(url.scheme(), "http" | "https")
        || url.password().is_some()
        || !url.username().is_empty()
    {
        return Err("Unsupported script address".into());
    }
    let mut key = url.clone();
    key.set_fragment(None);
    let res = sw::intercept(p, &key, network::Request::default()).map_err(|e| e.to_string())?;
    let mime = res
        .headers
        .get("content-type")
        .and_then(|s| s.split(';').next())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let valid = if json {
        mime == "application/json" || mime.ends_with("+json")
    } else {
        matches!(
            mime.as_str(),
            "text/javascript"
                | "application/javascript"
                | "application/ecmascript"
                | "text/ecmascript"
        )
    };
    if !(200..300).contains(&res.status) || !valid || res.body.len() > MAX_SOURCE {
        return Err(format!("Invalid script response {key}"));
    }
    String::from_utf8(res.body).map_err(|_| "Expected UTF-8 script".into())
}
/// One document, to be used on one thread. Only execute trusted input.
pub struct Runtime {
    engine: Engine,
    state: Rc<Page>,
    started: bool,
    restricted: Option<policy::Rules>,
}
impl Runtime {
    /// Parse the complete HTML. Scripts remain inert until start.
    pub fn new(url: &str, html: &str) -> Result<Self, String> {
        if html.len() > MAX_SOURCE {
            return Err("HTML exceeds 4 MiB".into());
        }
        let mut engine = Engine::for_page(url, Limits::default())?;
        let doc = Document::from(html);
        if doc.tree.len() > MAX_NODES || dom::check_depth(doc.root(), 0).is_err() {
            return Err("DOM size or depth limit".into());
        }
        let state = Rc::new(Page::new(doc, engine.base().clone()));
        let weak = Rc::downgrade(&state);
        engine.set_module_provider(move |url, json| {
            let p = weak.upgrade().ok_or("Page has closed")?;
            script_source(&p, url, json)
        });
        let c = engine.context();
        c.insert_data(state.clone());
        install(c).map_err(|e| e.to_string())?;
        Ok(Self {
            engine,
            state,
            started: false,
            restricted: None,
        })
    }
    pub fn restrict_scripts(&mut self, headers: &[String]) {
        self.engine.disable_string_compilation();
        self.set_network_enabled(false);
        self.restricted = Some(policy::Rules::new(headers));
    }
    pub fn seed_cookies(&self, visible: &str) {
        *self.state.visible_cookies.borrow_mut() = visible
            .split("; ")
            .filter_map(|x| x.split_once('='))
            .take(128)
            .map(|(k, v)| (k.into(), v.into()))
            .collect();
    }
    pub fn take_document_changes(&self) -> (Option<String>, Vec<String>) {
        (
            self.state.navigation.take(),
            self.state.document_writes.take(),
        )
    }
    /// Evaluate one script and perform a microtask checkpoint.
    pub fn eval(&mut self, code: &str) -> Report {
        let mut r = self.engine.eval(code);
        self.finish(&mut r);
        r
    }
    fn finish(&self, r: &mut Report) {
        r.errors.extend(self.state.errors.take());
        if !r.errors.is_empty() {
            r.kind = "error"
        }
    }
    pub fn html(&self) -> String {
        self.state.doc.html().to_string()
    }
    pub fn title(&self) -> String {
        dom::title(&self.state)
    }
    pub fn now_ms(&self) -> u64 {
        self.state.clock.get()
    }
    pub fn pending_tasks(&self) -> usize {
        self.state.tasks.borrow().len()
    }
    pub fn collect_garbage(&mut self) {
        self.engine.collect_garbage()
    }
    /// Register an approved text resource. GET requests prefer local resources.
    pub fn register_resource(&self, spec: &str, response: Resource) -> Result<(), String> {
        if !(200..=599).contains(&response.status)
            || matches!(response.status, 204 | 205 | 304) && !response.body.is_empty()
            || response.mime.contains(['\r', '\n', '\0'])
        {
            return Err("Invalid response metadata".into());
        }
        let url = self.state.resolve(spec)?;
        let mut resources = self.state.resources.borrow_mut();
        if resources.contains_key(&url) {
            return Err("Duplicate resource".into());
        }
        if resources.len() >= 128
            || response.body.len() > MAX_SOURCE
            || resources.values().map(|x| x.body.len()).sum::<usize>() + response.body.len()
                > 16 * 1024 * 1024
        {
            return Err("Resource limit".into());
        }
        resources.insert(url, response);
        Ok(())
    }
    pub fn register_module(&self, spec: &str, text: &str) -> Result<(), String> {
        self.engine
            .register(self.state.resolve(spec)?.as_str(), text)
    }
    fn ready(&mut self, next: &'static str, out: &mut Run) {
        if self.state.ready.replace(next) != next {
            out.merge(self.action(tasks::Action::Event(
                Some(self.state.root()),
                "readystatechange",
                false,
            )))
        }
    }
    /// Execute classic scripts followed by deferred scripts and modules. This operation is one-shot.
    pub fn start(&mut self) -> Run {
        let mut out = Run::default();
        if self.started {
            out.errors.push("Document already started".into());
            return out;
        }
        self.started = true;
        let state = self.state.clone();
        let mut deferred = Vec::new();
        let mut classic = Vec::new();
        for s in state.doc.select("script").nodes() {
            let kind = s
                .attr("type")
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            let module = kind == "module";
            if !(matches!(
                kind.as_str(),
                "" | "text/javascript"
                    | "application/javascript"
                    | "application/ecmascript"
                    | "text/ecmascript"
            ) || module)
                || (s.has_attr("nomodule") && !module)
            {
                continue;
            }
            if let Some(rules) = &self.restricted {
                if module
                    || s.has_attr("integrity")
                    || !rules.permits(&s.attr("nonce").unwrap_or_default(), s.has_attr("src"))
                {
                    continue;
                }
                if let Some(src) = s.attr("src")
                    && !state
                        .base_uri()
                        .join(&src)
                        .is_ok_and(|u| u.origin() == state.base.origin())
                {
                    continue;
                }
            }
            let item = (
                s.id,
                module,
                s.attr("src").map(|s| s.to_string()),
                s.text().to_string(),
            );
            if module || (s.has_attr("src") && s.has_attr("defer")) {
                deferred.push(item)
            } else {
                classic.push(item)
            }
        }
        if classic.len() + deferred.len() > 512 {
            out.errors.push("Script count exceeds 512".into());
            return out;
        }
        let first = classic.len();
        for (i, (id, module, path, body)) in classic.into_iter().chain(deferred).enumerate() {
            if i == first {
                self.ready("interactive", &mut out)
            }
            let result = (|| -> Result<Report, String> {
                let mut url = state.base_uri();
                if let Some(path) = path {
                    url = state.base_uri().join(&path).map_err(|e| e.to_string())?;
                    if module {
                        return Ok(self.engine.module(url.as_str()));
                    }
                    let body = script_source(&state, &url, false)?;
                    state.current.set(Some(id));
                    Ok(self.engine.eval_at(url.as_str(), &body))
                } else if module {
                    url.set_fragment(Some(&format!("inline-{i}")));
                    self.engine.register(url.as_str(), &body)?;
                    Ok(self.engine.module(url.as_str()))
                } else {
                    state.current.set(Some(id));
                    Ok(self.engine.eval_at(url.as_str(), &body))
                }
            })();
            state.current.set(None);
            let mut r = result.unwrap_or_else(Report::failure);
            self.finish(&mut r);
            out.merge(r)
        }
        self.ready("interactive", &mut out);
        out.merge(self.action(tasks::Action::Event(
            Some(state.root()),
            "DOMContentLoaded",
            true,
        )));
        self.ready("complete", &mut out);
        out.merge(self.action(tasks::Action::Event(None, "load", false)));
        out.clock_ms = self.now_ms();
        out.remaining = self.pending_tasks();
        out
    }
    pub fn click(&mut self, selector: &str) -> Report {
        let Ok(m) = Matcher::new(selector) else {
            return Report::failure("Invalid selector");
        };
        let Some(id) = self
            .state
            .doc
            .select_single_matcher(&m)
            .nodes()
            .first()
            .map(|n| n.id)
        else {
            return Report::failure("Click target missing");
        };
        self.action(tasks::Action::Event(Some(id), "click", true))
    }
}
fn install(c: &mut Context) -> JsResult<()> {
    let w = c.global_object();
    for name in ["window", "self", "top", "parent"] {
        define(&w, name, w.clone(), false, c)?
    }
    events::install(c)?;
    collections::install(c)?;
    dom::install(c)?;
    attributes::install(c)?;
    observer::install(c)?;
    tasks::install(c)?;
    urls::install(c)?;
    web::install(c)?;
    fetch::install(c)?;
    xhr::install(c)?;
    ws::install(c)?;
    sw::install(c)
}
