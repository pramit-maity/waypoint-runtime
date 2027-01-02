//! One in-memory classic service-worker registration per document session.
//! Requests and responses are copied across independent Boa contexts.
use super::*;
use boa_engine::builtins::promise::PromiseState;
use network::{Reply, Request};

struct Active {
    worker: Runtime,
    script: Url,
    scope: Url,
    registration: JsObject,
    handle: JsObject,
    controlled: bool,
}
#[derive(Default)]
pub(crate) struct Service {
    pub store: cache::Store,
    active: RefCell<Option<Active>>,
    ready: RefCell<Option<(JsPromise, JsFunction)>>,
    container: RefCell<Option<JsObject>>,
    current: RefCell<Option<JsObject>>,
    claim: Cell<bool>,
    waits: RefCell<Vec<JsPromise>>,
    response: RefCell<Option<JsPromise>>,
    messages: RefCell<Vec<serde_json::Value>>,
}
pub(crate) fn promise(result: Ret, c: &mut Context) -> Ret {
    Ok(match result {
        Ok(v) => JsPromise::resolve(v, c)?,
        Err(e) => JsPromise::reject(e, c)?,
    }
    .into())
}
fn secure(url: &Url) -> bool {
    url.scheme() == "https" || network::loopback(url)
}
fn active_scope(scope: &Url, client: &Url) -> bool {
    scope.origin() == client.origin() && client.as_str().starts_with(scope.as_str())
}
fn action(k: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    match k {
        "claim" => {
            p.sw.claim.set(true);
            promise(void(), c)
        }
        "skipWaiting" => promise(void(), c),
        "postMessage" => {
            required(a, 1)?;
            let value = a[0]
                .to_json(c)?
                .ok_or_else(|| typ("Expected JSON message"))?;
            if p.sw.messages.borrow().len() >= 128 {
                return Err(range("Message limit"));
            }
            p.sw.messages.borrow_mut().push(value);
            void()
        }
        _ => {
            let me = obj(t)?;
            if p.sw.current.borrow().as_ref() != Some(&me) {
                return Err(err("InvalidStateError", "Event dispatch ended", c));
            }
            required(a, 1)?;
            if k == "respondWith" && p.sw.response.borrow().is_some() {
                return Err(err("InvalidStateError", "Response already provided", c));
            }
            let v = JsPromise::resolve(a[0].clone(), c)?;
            if k == "respondWith" {
                p.sw.response.replace(Some(v));
            } else {
                p.sw.waits.borrow_mut().push(v)
            }
            void()
        }
    }
}
pub(crate) fn dispatch(
    kind: &str,
    request: Option<(Url, Request)>,
    data: Option<serde_json::Value>,
    c: &mut Context,
) -> JsResult<()> {
    let p = page(c);
    let event = events::extendable(kind, c);
    if let Some((url, req)) = request {
        define(
            &event,
            "request",
            fetch::as_request(url, req, None, c),
            false,
            c,
        )?;
        define(&event, "clientId", js("page"), false, c)?;
    }
    if let Some(v) = data {
        define(&event, "data", JsValue::from_json(&v, c)?, false, c)?;
        let source = JsObject::with_object_proto(c.intrinsics());
        methods(&source, &[("postMessage", 1)], action, c)?;
        define(&event, "source", source, false, c)?;
    }
    p.sw.current.replace(Some(event.clone()));
    let result = events::dispatch(c.global_object(), event, c);
    p.sw.current.take();
    result.map(|_| ())
}
fn settled(v: JsPromise) -> Result<JsValue, String> {
    match v.state() {
        PromiseState::Fulfilled(v) => Ok(v),
        PromiseState::Rejected(_) => Err("Service worker promise rejected".into()),
        PromiseState::Pending => Err("Worker did not settle within task budget".into()),
    }
}
fn run(
    worker: &mut Runtime,
    kind: &'static str,
    req: Option<(Url, Request)>,
    data: Option<serde_json::Value>,
) -> Result<Option<Reply>, String> {
    let p = worker.state.clone();
    p.sw.response.take();
    p.sw.waits.borrow_mut().clear();
    let event = worker.action(tasks::Action::Worker(kind, req, data));
    if !event.passed() {
        return Err(event.errors.join(", "));
    }
    let result = worker.advance(1000, 256);
    if !result.passed() {
        return Err(result.errors.join(", "));
    }
    for pending in p.sw.waits.take() {
        settled(pending)?;
    }
    if let Some(v) = p.sw.response.take() {
        let value = settled(v)?;
        return fetch::to_reply(&value).map(Some).map_err(|e| e.to_string());
    }
    Ok(None)
}
fn build_worker(parent: &Page, script: &Url, scope: &Url, source: &str) -> Result<Runtime, String> {
    let mut engine = Engine::for_page(script.as_str(), Limits::default())?;
    let mut state = Page::new(Document::from(""), script.clone());
    state.sw.store = parent.sw.store.clone();
    state.network.replace(parent.network.borrow().clone());
    state.resources.replace(parent.resources.borrow().clone());
    let state = Rc::new(state);
    let c = engine.context();
    c.insert_data(state.clone());
    let setup = (|| -> JsResult<()> {
        let w = c.global_object();
        define(&w, "self", w.clone(), false, c)?;
        define(&w, "isSecureContext", true, false, c)?;
        events::install(c)?;
        tasks::install(c)?;
        urls::install(c)?;
        web::install(c)?;
        fetch::install(c)?;
        cache::install(c)?;
        let extend = class("ExtendableEvent", Some("Event"), None, c)?;
        methods(&extend, &[("waitUntil", 1)], action, c)?;
        let ev = class("FetchEvent", Some("ExtendableEvent"), None, c)?;
        methods(&ev, &[("respondWith", 1)], action, c)?;
        let clients = JsObject::with_object_proto(c.intrinsics());
        methods(&clients, &[("claim", 0)], action, c)?;
        define(&w, "clients", clients, false, c)?;
        methods(&w, &[("skipWaiting", 0)], action, c)?;
        let reg = JsObject::with_object_proto(c.intrinsics());
        define(&reg, "scope", js(scope.as_str()), false, c)?;
        define(&w, "registration", reg, false, c)
    })();
    setup.map_err(|e| e.to_string())?;
    let mut worker = Runtime {
        restricted: None,
        engine,
        state,
        started: true,
    };
    let r = worker.eval(source);
    if !r.passed() {
        return Err(r.errors.join(", "));
    }
    run(&mut worker, "install", None, None)?;
    run(&mut worker, "activate", None, None)?;
    Ok(worker)
}
fn matches_registration(active: &Active, url: &Url) -> bool {
    active_scope(&active.scope, url)
}
fn register(a: &[JsValue], c: &mut Context) -> Ret {
    required(a, 1)?;
    let p = page(c);
    let script = p
        .resolve(&arg(a, 0, c)?)
        .map_err(|_| err("SecurityError", "Worker must be same origin", c))?;
    let opts = a.get_or_undefined(1);
    let ty = value_opt(opts, "type", c)?;
    if !ty.is_undefined() && text(&ty, c)? != "classic" {
        return Err(err(
            "NotSupportedError",
            "Expected a classic service worker",
            c,
        ));
    }
    let default = script.join("./").map_err(|_| typ("Invalid worker path"))?;
    let scope_arg = value_opt(opts, "scope", c)?;
    let scope = if scope_arg.is_undefined() {
        default.clone()
    } else {
        p.resolve(&text(&scope_arg, c)?)
            .map_err(|_| err("SecurityError", "Invalid worker scope", c))?
    };
    for url in [&script, &scope] {
        let path = url.path().to_ascii_lowercase();
        if path.contains("%2f") || path.contains("%5c") {
            return Err(typ("Encoded path separator"));
        }
    }
    if let Some(active) = p.sw.active.borrow().as_ref()
        && active.script == script
        && active.scope == scope
    {
        return Ok(active.registration.clone().into());
    }
    let res = fetch::reply(
        &p,
        &script,
        Request {
            mode: "same-origin".into(),
            redirect: "error".into(),
            ..Default::default()
        },
    )?;
    if !(200..300).contains(&res.status)
        || !res.headers.get("content-type").is_some_and(|x| {
            matches!(
                x.split(';')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase()
                    .as_str(),
                "application/javascript"
                    | "text/javascript"
                    | "application/ecmascript"
                    | "text/ecmascript"
            )
        })
    {
        return Err(err(
            "SecurityError",
            "Expected JavaScript service worker response",
            c,
        ));
    }
    let allowed = match res.headers.get("service-worker-allowed") {
        Some(v) => script.join(v).map_err(|_| typ("Invalid allowed scope"))?,
        None => default,
    };
    if scope.origin() != allowed.origin() || !scope.path().starts_with(allowed.path()) {
        return Err(err("SecurityError", "Scope is outside the allowed path", c));
    }
    let source = String::from_utf8(res.body).map_err(|_| typ("Worker is not UTF-8"))?;
    let worker = build_worker(&p, &script, &scope, &source).map_err(typ)?;
    let covered = active_scope(&scope, &p.base);
    let controlled = covered && worker.state.sw.claim.get();
    let handle = instance("ServiceWorker", (), c);
    define(&handle, "scriptURL", js(script.as_str()), false, c)?;
    define(&handle, "state", js("activated"), false, c)?;
    let reg = instance("ServiceWorkerRegistration", (), c);
    define(&reg, "scope", js(scope.as_str()), false, c)?;
    define(&reg, "active", handle.clone(), false, c)?;
    for key in ["installing", "waiting"] {
        define(&reg, key, JsValue::null(), false, c)?;
    }
    p.sw.active.replace(Some(Active {
        worker,
        script,
        scope,
        registration: reg.clone(),
        handle,
        controlled,
    }));
    if covered {
        let resolve = p.sw.ready.borrow().as_ref().map(|(_, v)| v.clone());
        if let Some(resolve) = resolve {
            resolve.call(&JsValue::undefined(), &[reg.clone().into()], c)?;
        }
    }
    if controlled && let Some(container) = p.sw.container.borrow().clone() {
        events::fire(container, "controllerchange", false, false, c)?;
    }
    Ok(reg.into())
}
fn container(k: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    if k == "controller" {
        return Ok(p
            .sw
            .active
            .borrow()
            .as_ref()
            .filter(|a| a.controlled)
            .map(|v| v.handle.clone().into())
            .unwrap_or_else(JsValue::null));
    }
    if k == "ready" {
        return Ok(p
            .sw
            .ready
            .borrow()
            .as_ref()
            .ok_or_else(|| typ("Not a client"))?
            .0
            .clone()
            .into());
    }
    if k == "postMessage" {
        required(a, 1)?;
        let data = a[0]
            .to_json(c)?
            .ok_or_else(|| typ("Expected JSON message"))?;
        let source = obj(t)?;
        let messages = {
            let mut active = p.sw.active.borrow_mut();
            let v = active
                .as_mut()
                .filter(|x| x.handle == source)
                .ok_or_else(|| typ("Worker inactive"))?;
            v.worker.set_transport(p.network.borrow().clone());
            run(&mut v.worker, "message", None, Some(data)).map_err(typ)?;
            v.worker.state.sw.messages.take()
        };
        let target =
            p.sw.container
                .borrow()
                .clone()
                .ok_or_else(|| typ("No client"))?;
        for data in messages {
            let ev = events::message(c);
            define(&ev, "data", JsValue::from_json(&data, c)?, false, c)?;
            define(&ev, "source", source.clone(), false, c)?;
            events::dispatch(target.clone(), ev, c)?;
        }
        return void();
    }
    let result = (|| -> Ret {
        match k {
            "register" => register(a, c),
            "unregister" => {
                let reg = obj(t)?;
                let valid =
                    p.sw.active
                        .borrow()
                        .as_ref()
                        .is_some_and(|v| v.registration == reg);
                if valid {
                    p.sw.active.take();
                }
                Ok(valid.into())
            }
            "getRegistrations" => {
                let list =
                    p.sw.active
                        .borrow()
                        .iter()
                        .map(|a| a.registration.clone().into())
                        .collect::<Vec<_>>();
                Ok(array(list, c))
            }
            _ => {
                let url = if a.get_or_undefined(0).is_undefined() {
                    p.base.clone()
                } else {
                    p.resolve(&arg(a, 0, c)?).map_err(typ)?
                };
                Ok(p.sw
                    .active
                    .borrow()
                    .as_ref()
                    .filter(|a| matches_registration(a, &url))
                    .map(|a| a.registration.clone().into())
                    .unwrap_or_else(JsValue::undefined))
            }
        }
    })();
    promise(result, c)
}
pub(crate) fn intercept(p: &Page, url: &Url, req: Request) -> JsResult<Reply> {
    if url.scheme() != "data"
        && let Some(active) = p.sw.active.borrow_mut().as_mut().filter(|v| v.controlled)
    {
        active.worker.set_transport(p.network.borrow().clone());
        active
            .worker
            .state
            .resources
            .replace(p.resources.borrow().clone());
        let result = run(
            &mut active.worker,
            "fetch",
            Some((url.clone(), req.clone())),
            None,
        )
        .map_err(typ)?;
        if let Some(res) = result {
            return Ok(res);
        }
    }
    fetch::reply(p, url, req)
}
pub(crate) fn install(c: &mut Context) -> JsResult<()> {
    let p = page(c);
    let w = c.global_object();
    let nav = JsObject::with_object_proto(c.intrinsics());
    let secure = secure(&p.base);
    define(&w, "isSecureContext", secure, false, c)?;
    // Match the current English desktop UI without exposing OS locale data.
    define(&nav, "language", js("en-US"), false, c)?;
    let languages = array([js("en-US"), js("en")], c);
    define(&nav, "languages", languages, false, c)?;
    define(&nav, "userAgent", js("Waypoint/0.7.0"), false, c)?;
    define(&w, "navigator", nav.clone(), false, c)?;
    if !secure {
        return Ok(());
    }
    cache::install(c)?;
    let proto = class("ServiceWorkerContainer", Some("EventTarget"), None, c)?;
    access(&proto, &["controller", "ready"], container, None, c)?;
    methods(
        &proto,
        &[
            ("register", 1),
            ("getRegistration", 0),
            ("getRegistrations", 0),
        ],
        container,
        c,
    )?;
    let reg = class("ServiceWorkerRegistration", Some("EventTarget"), None, c)?;
    methods(&reg, &[("unregister", 0)], container, c)?;
    let worker = class("ServiceWorker", Some("EventTarget"), None, c)?;
    methods(&worker, &[("postMessage", 1)], container, c)?;
    let container = instance("ServiceWorkerContainer", (), c);
    let (ready, fns) = JsPromise::new_pending(c);
    p.sw.ready.replace(Some((ready, fns.resolve)));
    p.sw.container.replace(Some(container.clone()));
    define(&nav, "serviceWorker", container, false, c)
}
