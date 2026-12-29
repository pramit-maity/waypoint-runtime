//! Buffered XMLHttpRequest using the same broker and worker as fetch.
use super::*;
use network::{Reply, Request};
#[derive(Debug, Trace, Finalize, JsData, Default)]
struct Xhr {
    #[unsafe_ignore_trace]
    url: Option<Url>,
    #[unsafe_ignore_trace]
    request: Request,
    #[unsafe_ignore_trace]
    reply: Option<Reply>,
    state: u32,
    serial: u32,
    sent: bool,
    credentials: bool,
    kind: String,
    response: Option<JsValue>,
}
fn fire(o: &JsObject, kind: &str, c: &mut Context) -> JsResult<()> {
    events::fire(o.clone(), kind, false, false, c).map(|_| ())
}
fn transition(o: &JsObject, state: u32, c: &mut Context) -> JsResult<()> {
    o.downcast_mut::<Xhr>()
        .ok_or_else(|| typ("Expected XMLHttpRequest"))?
        .state = state;
    fire(o, "readystatechange", c)
}
fn read(k: &str, t: &JsValue, _: &[JsValue], c: &mut Context) -> Ret {
    let o = obj(t)?;
    let x = o
        .downcast_ref::<Xhr>()
        .ok_or_else(|| typ("Expected XMLHttpRequest"))?;
    let reply = x.reply.as_ref().filter(|_| x.state >= 2);
    match k {
        "readyState" => Ok(x.state.into()),
        "responseType" => Ok(js(&x.kind)),
        "withCredentials" => Ok(x.credentials.into()),
        "status" => Ok(reply.map_or(0, |r| u32::from(r.status)).into()),
        "statusText" => Ok(js(reply.map_or("", |r| &r.status_text))),
        "responseURL" => Ok(js(reply.map_or("", |r| &r.url))),
        "responseText" if !matches!(x.kind.as_str(), "" | "text") => {
            Err(err("InvalidStateError", "Response is not text", c))
        }
        _ if matches!(x.kind.as_str(), "" | "text") => Ok(js(reply
            .filter(|_| x.state >= 3)
            .map_or_else(String::new, |r| fetch::decode(&r.body)))),
        _ => Ok(x.response.clone().unwrap_or_else(JsValue::null)),
    }
}
fn set(k: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let o = obj(t)?;
    let v = a.get_or_undefined(0);
    let kind = if k == "responseType" {
        text(v, c)?
    } else {
        String::new()
    };
    let mut x = o
        .downcast_mut::<Xhr>()
        .ok_or_else(|| typ("Expected XMLHttpRequest"))?;
    if x.state >= 3 || k == "withCredentials" && x.sent {
        return Err(err("InvalidStateError", "Request in progress", c));
    }
    if k == "withCredentials" {
        x.credentials = v.to_boolean()
    } else if matches!(kind.as_str(), "" | "text" | "json" | "arraybuffer") {
        x.kind = kind
    }
    void()
}
fn op(k: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    if k == "XMLHttpRequest" {
        return Ok(instance(k, Xhr::default(), c).into());
    }
    let o = obj(t)?;
    let p = page(c);
    if !o.is::<Xhr>() {
        return Err(typ("Expected XMLHttpRequest"));
    }
    match k {
        "open" => {
            required(a, 2)?;
            if !a.get_or_undefined(2).is_undefined() && !a[2].to_boolean() {
                return Err(err("NotSupportedError", "Synchronous XHR unavailable", c));
            }
            let method = arg(a, 0, c)?.to_ascii_uppercase();
            if !matches!(
                method.as_str(),
                "GET" | "HEAD" | "POST" | "PUT" | "DELETE" | "OPTIONS" | "PATCH"
            ) {
                return Err(err("SecurityError", "Unsupported method", c));
            }
            let url = p
                .base_uri()
                .join(&arg(a, 1, c)?)
                .map_err(|_| err("SyntaxError", "Invalid URL", c))?;
            if !matches!(url.scheme(), "http" | "https" | "data")
                || url.password().is_some()
                || !url.username().is_empty()
            {
                return Err(typ("Unsupported URL"));
            }
            {
                let mut x = o.downcast_mut::<Xhr>().unwrap();
                x.serial = x.serial.wrapping_add(1);
                x.request = Request {
                    method,
                    ..Default::default()
                };
                x.url = Some(url);
                x.sent = false;
                x.reply = None;
                x.response = None;
            }
            transition(&o, 1, c)?;
        }
        "setRequestHeader" => {
            required(a, 2)?;
            let key = fetch::header_name(&arg(a, 0, c)?)?;
            let v = fetch::header_value(&arg(a, 1, c)?)?;
            let mut x = o.downcast_mut::<Xhr>().unwrap();
            if x.state != 1 || x.sent {
                return Err(err("InvalidStateError", "Request is not open", c));
            }
            x.request
                .headers
                .entry(key)
                .and_modify(|s| {
                    s.push_str(", ");
                    s.push_str(&v)
                })
                .or_insert(v);
        }
        "getResponseHeader" => {
            required(a, 1)?;
            let key = arg(a, 0, c)?.to_ascii_lowercase();
            let x = o.downcast_ref::<Xhr>().unwrap();
            return Ok(x
                .reply
                .as_ref()
                .and_then(|r| r.headers.get(&key))
                .map(js)
                .unwrap_or_else(JsValue::null));
        }
        "getAllResponseHeaders" => {
            let x = o.downcast_ref::<Xhr>().unwrap();
            let mut s = String::new();
            if let Some(r) = &x.reply {
                for (k, v) in &r.headers {
                    s.push_str(&format!("{k}: {v}\r\n"))
                }
            }
            return Ok(js(s));
        }
        "send" => {
            let (mut req, id) = {
                let x = o.downcast_ref::<Xhr>().unwrap();
                if x.state != 1 || x.sent {
                    return Err(err("InvalidStateError", "Request is not open", c));
                }
                (x.request.clone(), x.serial)
            };
            let input = a.get_or_undefined(0);
            if !input.is_null_or_undefined() && !matches!(req.method.as_str(), "GET" | "HEAD") {
                req.body = fetch::body_bytes(input, &mut req.headers, c)?
            }
            {
                let mut x = o.downcast_mut::<Xhr>().unwrap();
                if x.serial != id || x.sent {
                    return Err(err("InvalidStateError", "Request was changed", c));
                }
                if x.credentials {
                    req.credentials = "include".into()
                }
                x.request = req;
                x.sent = true;
            }
            tasks::schedule(p.clock.get(), tasks::Action::Xhr(o.clone(), id), None, c)?;
            fire(&o, "loadstart", c)?;
        }
        _ => {
            let (active, id) = {
                let mut x = o.downcast_mut::<Xhr>().unwrap();
                x.serial = x.serial.wrapping_add(1);
                let active = x.sent;
                x.sent = false;
                x.reply = None;
                x.response = None;
                (active, x.serial)
            };
            if active {
                transition(&o, 4, c)?;
                fire(&o, "abort", c)?;
                fire(&o, "loadend", c)?;
            }
            let mut x = o.downcast_mut::<Xhr>().unwrap();
            if x.serial == id {
                x.state = 0
            }
        }
    }
    void()
}
pub(crate) fn deliver(o: JsObject, id: u32, c: &mut Context) -> JsResult<()> {
    let current = || o.downcast_ref::<Xhr>().is_some_and(|x| x.serial == id);
    if !current() {
        return Ok(());
    }
    let (url, request) = {
        let x = o.downcast_ref::<Xhr>().unwrap();
        (
            x.url.clone().ok_or_else(|| typ("Missing XHR URL"))?,
            x.request.clone(),
        )
    };
    let head = request.method == "HEAD";
    let Ok(mut reply) = sw::intercept(&page(c), &url, request) else {
        o.downcast_mut::<Xhr>().unwrap().sent = false;
        transition(&o, 4, c)?;
        if current() {
            fire(&o, "error", c)?;
            fire(&o, "loadend", c)?
        }
        return Ok(());
    };
    if head {
        reply.body.clear()
    }
    if reply.url.is_empty() {
        reply.url = url.into()
    }
    o.downcast_mut::<Xhr>().unwrap().reply = Some(reply);
    for phase in [2, 3] {
        transition(&o, phase, c)?;
        if !current() {
            return Ok(());
        }
    }
    fire(&o, "progress", c)?;
    if !current() {
        return Ok(());
    }
    let (kind, body) = {
        let x = o.downcast_ref::<Xhr>().unwrap();
        (x.kind.clone(), x.reply.as_ref().unwrap().body.clone())
    };
    let result = match kind.as_str() {
        "json" => serde_json::from_slice(&body)
            .ok()
            .and_then(|v| JsValue::from_json(&v, c).ok()),
        "arraybuffer" => Some(JsUint8Array::from_iter(body, c)?.get(js_string!("buffer"), c)?),
        _ => None,
    };
    {
        let mut x = o.downcast_mut::<Xhr>().unwrap();
        x.sent = false;
        x.response = result;
    }
    transition(&o, 4, c)?;
    if current() {
        fire(&o, "load", c)?;
        fire(&o, "loadend", c)?
    }
    Ok(())
}
pub(crate) fn install(c: &mut Context) -> JsResult<()> {
    let proto = class("XMLHttpRequest", Some("EventTarget"), Some((0, op)), c)?;
    methods(
        &proto,
        &[
            ("open", 2),
            ("send", 0),
            ("abort", 0),
            ("setRequestHeader", 2),
            ("getResponseHeader", 1),
            ("getAllResponseHeaders", 0),
        ],
        op,
        c,
    )?;
    access(
        &proto,
        &[
            "status",
            "statusText",
            "response",
            "responseText",
            "responseURL",
            "readyState",
        ],
        read,
        None,
        c,
    )?;
    access(
        &proto,
        &["responseType", "withCredentials"],
        read,
        Some(set),
        c,
    )?;
    let ctor = obj(&proto.get(js_string!("constructor"), c)?)?;
    for (i, k) in ["UNSENT", "OPENED", "HEADERS_RECEIVED", "LOADING", "DONE"]
        .iter()
        .enumerate()
    {
        define(&proto, k, i, false, c)?;
        define(&ctor, k, i, false, c)?
    }
    Ok(())
}
