use super::*;
use socket::{Command, ResultFrame};
#[derive(Debug, Trace, Finalize, JsData)]
#[boa_gc(unsafe_empty_trace)]
struct Socket {
    id: u32,
    url: String,
    origin: String,
    state: Cell<u32>,
    protocol: RefCell<String>,
    offers: Vec<String>,
}
fn read(k: &str, t: &JsValue, _: &[JsValue], _: &mut Context) -> Ret {
    let o = obj(t)?;
    let s = o
        .downcast_ref::<Socket>()
        .ok_or_else(|| typ("Expected WebSocket"))?;
    Ok(match k {
        "readyState" => s.state.get().into(),
        "url" => js(&s.url),
        "protocol" => js(&*s.protocol.borrow()),
        "bufferedAmount" => 0.into(),
        "binaryType" => js("arraybuffer"),
        _ => js(""),
    })
}
fn api(k: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    if k == "WebSocket" {
        required(a, 1)?;
        let mut url = p
            .base_uri()
            .join(&arg(a, 0, c)?)
            .map_err(|_| err("SyntaxError", "Invalid URL", c))?;
        let scheme = match url.scheme() {
            "https" | "wss" => "wss",
            "http" | "ws" => "ws",
            _ => return Err(err("SyntaxError", "Invalid scheme", c)),
        };
        url.set_scheme(scheme).map_err(|_| typ("Invalid URL"))?;
        if url.fragment().is_some() || url.password().is_some() || !url.username().is_empty() {
            return Err(err("SyntaxError", "Invalid WebSocket URL", c));
        }
        if scheme == "ws" && p.base.scheme() == "https" {
            return Err(err("SecurityError", "Insecure socket", c));
        }
        let mut offers = vec![];
        if let Some(o) = a.get_or_undefined(1).as_object().filter(|v| v.is_array()) {
            let v = JsArray::from_object(o)?;
            let n = v.length(c)?;
            if n > 32 {
                return Err(range("Protocol limit"));
            }
            for i in 0..n {
                offers.push(text(&v.get(i, c)?, c)?)
            }
        } else if !a.get_or_undefined(1).is_undefined() {
            offers.push(arg(a, 1, c)?)
        }
        for (i, v) in offers.iter().enumerate() {
            if offers[..i].contains(v) || fetch::header_name(v).is_err() {
                return Err(err("SyntaxError", "Invalid socket protocol", c));
            }
        }
        let id = p.next_id.get();
        let origin = url.origin().ascii_serialization();
        let o = instance(
            k,
            Socket {
                id,
                url: url.into(),
                state: Cell::new(0),
                origin,
                offers,
                protocol: RefCell::default(),
            },
            c,
        );
        tasks::schedule(p.clock.get(), tasks::Action::WebSocket(o.clone()), None, c)?;
        return Ok(o.into());
    }
    let o = obj(t)?;
    let s = o
        .downcast_ref::<Socket>()
        .ok_or_else(|| typ("Expected WebSocket"))?;
    if s.state.get() >= 2 {
        return void();
    }
    let command = if k == "close" {
        let code = if a.get_or_undefined(0).is_undefined() {
            1000
        } else {
            a[0].to_u32(c)?
        };
        let reason = if a.get_or_undefined(1).is_undefined() {
            String::new()
        } else {
            arg(a, 1, c)?
        };
        if code != 1000 && !(3000..5000).contains(&code) {
            return Err(err("InvalidAccessError", "Invalid close code", c));
        }
        if reason.len() > 123 {
            return Err(err("SyntaxError", "Close reason too long", c));
        }
        if s.state.replace(2) == 0 {
            return void();
        }
        Command::Close(code as u16, reason)
    } else {
        required(a, 1)?;
        if s.state.get() == 0 {
            return Err(err("InvalidStateError", "Connecting", c));
        }
        if let Some(bytes) = web::bytes(&a[0], c)? {
            Command::Bytes(bytes)
        } else {
            Command::Text(arg(a, 0, c)?)
        }
    };
    let transport = p.sockets.borrow().clone().ok_or_else(|| typ("Offline"))?;
    transport(s.id, command).map_err(typ)?;
    void()
}
pub(crate) fn step(o: JsObject, c: &mut Context) -> JsResult<()> {
    let p = page(c);
    let s = o
        .downcast_ref::<Socket>()
        .ok_or_else(|| typ("Expected WebSocket"))?;
    let cmd = if s.state.get() == 0 {
        Command::Open(s.url.clone(), s.offers.clone())
    } else {
        Command::Read
    };
    let transport = p.sockets.borrow().clone();
    let result = transport
        .ok_or_else(|| "Offline".to_owned())
        .and_then(|f| f(s.id, cmd));
    match result {
        Ok(ResultFrame::Open(protocol)) => {
            s.protocol.replace(protocol);
            s.state.set(1);
            events::fire(o.clone(), "open", false, false, c)?;
        }
        Ok(v @ (ResultFrame::Text(_) | ResultFrame::Bytes(_))) => {
            let data = match v {
                ResultFrame::Text(v) => js(v),
                ResultFrame::Bytes(v) => {
                    JsUint8Array::from_iter(v, c)?.get(js_string!("buffer"), c)?
                }
                _ => unreachable!(),
            };
            let event = events::message(c);
            define(&event, "data", data, false, c)?;
            define(&event, "origin", js(&s.origin), false, c)?;
            events::dispatch(o.clone(), event, c)?;
        }
        Ok(ResultFrame::None) => {}
        other => {
            let (code, reason, clean) = if let Ok(ResultFrame::Closed(code, reason)) = other {
                (code, reason, true)
            } else {
                (1006, String::new(), false)
            };
            s.state.set(3);
            if !clean {
                events::fire(o.clone(), "error", false, false, c)?;
            }
            let event = events::simple_event("Event", "close", c);
            define(&event, "code", u32::from(code), false, c)?;
            define(&event, "reason", js(reason), false, c)?;
            define(&event, "wasClean", clean, false, c)?;
            return events::dispatch(o.clone(), event, c).map(|_| ());
        }
    }
    tasks::schedule(
        p.clock.get().saturating_add(10),
        tasks::Action::WebSocket(o.clone()),
        None,
        c,
    )?;
    Ok(())
}
pub(crate) fn install(c: &mut Context) -> JsResult<()> {
    let proto = class("WebSocket", Some("EventTarget"), Some((1, api)), c)?;
    access(
        &proto,
        &[
            "readyState",
            "url",
            "protocol",
            "extensions",
            "bufferedAmount",
        ],
        read,
        None,
        c,
    )?;
    access(&proto, &["binaryType"], read, Some(|_, _, _, _| void()), c)?;
    methods(&proto, &[("send", 1), ("close", 0)], api, c)?;
    let ctor = obj(&proto.get(js_string!("constructor"), c)?)?;
    for (i, k) in ["CONNECTING", "OPEN", "CLOSING", "CLOSED"]
        .iter()
        .enumerate()
    {
        define(&ctor, k, i, false, c)?;
        define(&proto, k, i, false, c)?
    }
    Ok(())
}
