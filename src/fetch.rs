use super::*;
#[derive(Clone, Debug)]
pub struct Resource {
    pub status: u16,
    pub mime: String,
    pub body: String,
    pub delay_ms: u64,
}
impl Resource {
    pub fn new(mime: &str, body: impl Into<String>) -> Self {
        Self {
            status: 200,
            mime: mime.into(),
            body: body.into(),
            delay_ms: 0,
        }
    }
}
#[derive(Debug, Trace, Finalize, JsData)]
#[boa_gc(unsafe_empty_trace)]
struct Headers(BTreeMap<String, String>);
#[derive(Debug, Trace, Finalize, JsData)]
struct Response {
    stream: Option<JsObject>,
    has_body: bool,
    kind: String,
    redirected: bool,
    status_text: String,
    body: Vec<u8>,
    url: String,
    status: u16,
    used: bool,
    headers: JsObject,
}
#[derive(Clone)]
pub(crate) struct Delivery {
    url: Url,
    request: Request,
    pub(crate) signal: Option<JsObject>,
    resolve: JsFunction,
    reject: JsFunction,
}
pub(crate) fn header_name(value: &str) -> JsResult<String> {
    if value.is_empty()
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_\x60|~".contains(&b))
    {
        return Err(typ("Invalid header name"));
    }
    Ok(value.to_ascii_lowercase())
}
pub(crate) fn header_value(value: &str) -> JsResult<String> {
    if value.contains(['\0', '\n', '\r']) {
        return Err(typ("Invalid header value"));
    }
    Ok(value.trim_matches([' ', '\t']).to_string())
}
fn read_headers(v: &JsValue, c: &mut Context) -> JsResult<BTreeMap<String, String>> {
    let mut result = BTreeMap::new();
    if v.is_undefined() {
        return Ok(result);
    }
    let o = obj(v)?;
    if let Some(h) = o.downcast_ref::<Headers>() {
        return Ok(h.0.clone());
    }
    for (k, v) in urls::pairs(v, c)? {
        let key = header_name(&k)?;
        let value = header_value(&v)?;
        result
            .entry(key)
            .and_modify(|v: &mut String| {
                v.push_str(", ");
                v.push_str(&value)
            })
            .or_insert(value);
    }
    Ok(result)
}
fn headers(name: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    if name == "Headers" {
        let map = read_headers(a.get_or_undefined(0), c)?;
        return Ok(instance("Headers", Headers(map), c).into());
    }
    let o = obj(t)?;
    if matches!(name, "entries" | "keys" | "values" | "forEach") {
        let items = o
            .downcast_ref::<Headers>()
            .ok_or_else(|| typ("Invalid Headers"))?
            .0
            .clone();
        if name == "forEach" {
            let f = a
                .get_or_undefined(0)
                .as_callable()
                .ok_or_else(|| typ("Expected handler"))?;
            for (k, v) in items {
                f.call(a.get_or_undefined(1), &[js(v), js(k), t.clone()], c)?;
            }
            return void();
        }
        let values = items
            .into_iter()
            .map(|(key, value)| match name {
                "keys" => js(key),
                "values" => js(value),
                _ => array([js(key), js(value)], c),
            })
            .collect();
        return web::iterator(values, c);
    }
    required(a, 1)?;
    let k = header_name(&arg(a, 0, c)?)?;
    let v = if matches!(name, "append" | "set") {
        required(a, 2)?;
        header_value(&arg(a, 1, c)?)?
    } else {
        String::new()
    };
    let mut h = o
        .downcast_mut::<Headers>()
        .ok_or_else(|| typ("Invalid Headers"))?;
    match name {
        "get" => return Ok(h.0.get(&k).map(js).unwrap_or_else(JsValue::null)),
        "has" => return Ok(h.0.contains_key(&k).into()),
        "delete" => {
            h.0.remove(&k);
        }
        "append" => {
            h.0.entry(k)
                .and_modify(|s| {
                    s.push_str(", ");
                    s.push_str(&v)
                })
                .or_insert(v);
        }
        _ => {
            h.0.insert(k, v);
        }
    }
    void()
}
fn response(name: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    if matches!(name, "Response" | "staticJson") {
        let opts = a.get_or_undefined(1);
        let status = value_opt(opts, "status", c)?;
        let code = if status.is_undefined() {
            200
        } else {
            status.to_u32(c)?
        };
        if !(200..=599).contains(&code) {
            return Err(range("Invalid status"));
        }
        let has_body = name == "staticJson" || !a.get_or_undefined(0).is_null_or_undefined();
        if has_body && matches!(code, 204 | 205 | 304) {
            return Err(typ("This status cannot have a body"));
        }
        let mut map = read_headers(&value_opt(opts, "headers", c)?, c)?;
        let body = if name == "staticJson" {
            required(a, 1)?;
            let json = obj(&c.global_object().get(js_string!("JSON"), c)?)?;
            let f = json
                .get(js_string!("stringify"), c)?
                .as_callable()
                .ok_or_else(|| typ("Missing JSON.stringify"))?;
            let val = f.call(&json.into(), &a[..1], c)?;
            if val.is_undefined() {
                return Err(typ("Value cannot be serialized"));
            }
            map.entry("content-type".into())
                .or_insert("application/json".into());
            text(&val, c)?.into_bytes()
        } else if has_body {
            body_bytes(&a[0], &mut map, c)?
        } else {
            Vec::new()
        };
        let headers = instance("Headers", Headers(map), c);
        return Ok(instance(
            "Response",
            Response {
                stream: None,
                has_body,
                body,
                url: String::new(),
                status: code as u16,
                kind: "default".into(),
                redirected: false,
                status_text: {
                    let v = value_opt(opts, "statusText", c)?;
                    if v.is_undefined() {
                        String::new()
                    } else {
                        let s = text(&v, c)?;
                        if s.contains(['\r', '\n']) {
                            return Err(typ("Invalid status text"));
                        }
                        s
                    }
                },
                used: false,
                headers,
            },
            c,
        )
        .into());
    }
    let o = obj(t)?;
    let (body, used) = {
        let mut r = o
            .downcast_mut::<Response>()
            .ok_or_else(|| typ("Expected Response"))?;
        match name {
            "status" => return Ok(u32::from(r.status).into()),
            "redirected" => return Ok(r.redirected.into()),
            "type" => return Ok(js(&r.kind)),
            "statusText" => return Ok(js(&r.status_text)),
            "ok" => return Ok((200..300).contains(&r.status).into()),
            "bodyUsed" => return Ok(r.used.into()),
            "body" => {
                if !r.has_body {
                    return Ok(JsValue::null());
                }
                let pos = if r.used { r.body.len() } else { 0 };
                let stream = r.stream.get_or_insert_with(|| {
                    instance(
                        "ReadableStream",
                        Stream {
                            owner: o.clone(),
                            pos,
                            locked: false,
                        },
                        c,
                    )
                });
                return Ok(stream.clone().into());
            }
            "url" => return Ok(js(&r.url)),
            "headers" => return Ok(r.headers.clone().into()),
            "clone" => {
                if r.used || locked(&r) {
                    return Err(typ("Response body already consumed"));
                }
                let map = r
                    .headers
                    .downcast_ref::<Headers>()
                    .ok_or_else(|| typ("Invalid Headers"))?
                    .0
                    .clone();
                let clone = Response {
                    stream: None,
                    has_body: r.has_body,
                    used: false,
                    headers: instance("Headers", Headers(map), c),
                    url: r.url.clone(),
                    body: r.body.clone(),
                    status: r.status,
                    kind: r.kind.clone(),
                    redirected: r.redirected,
                    status_text: r.status_text.clone(),
                };
                return Ok(instance("Response", clone, c).into());
            }
            _ => {}
        }
        if locked(&r) {
            return sw::promise(Err(typ("Body is locked")), c);
        }
        if let Some(stream) = &r.stream
            && let Some(mut stream) = stream.downcast_mut::<Stream>()
        {
            stream.pos = r.body.len()
        }
        (
            r.body.clone(),
            r.has_body && std::mem::replace(&mut r.used, true),
        )
    };
    let result = (|| -> Ret {
        if used {
            return Err(typ("Response body already consumed"));
        }
        match name {
            "json" => {
                let decoded = decode(&body);
                let v = serde_json::from_str(&decoded)
                    .map_err(|_| JsNativeError::syntax().with_message("Invalid JSON"))?;
                JsValue::from_json(&v, c)
            }
            "arrayBuffer" | "bytes" => {
                let bytes = JsUint8Array::from_iter(body, c)?;
                if name == "arrayBuffer" {
                    bytes.get(js_string!("buffer"), c)
                } else {
                    Ok(bytes.into())
                }
            }
            _ => Ok(js(decode(&body))),
        }
    })();
    Ok(match result {
        Ok(v) => JsPromise::resolve(v, c)?,
        Err(e) => JsPromise::reject(e, c)?,
    }
    .into())
}
pub(crate) fn decode(body: &[u8]) -> String {
    String::from_utf8_lossy(body.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(body)).into_owned()
}
type Fields = BTreeMap<String, String>;
// String-valued multipart fields. File transfer requires a separate Blob and File layer.
fn multipart(entries: Vec<(String, String)>, headers: &mut Fields) -> JsResult<Vec<u8>> {
    use std::fmt::Write;
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).map_err(|_| typ("Cannot allocate form boundary"))?;
    let boundary = format!("----WaypointForm{:032x}", u128::from_le_bytes(random));
    headers
        .entry("content-type".into())
        .or_insert_with(|| format!("multipart/form-data; boundary={boundary}"));
    let mut body = String::new();
    let normalize = |s: &str| {
        s.replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\n', "\r\n")
    };
    for (name, value) in entries {
        let name = normalize(&name)
            .replace('\r', "%0D")
            .replace('\n', "%0A")
            .replace('"', "%22");
        let value = normalize(&value);
        write!(
            body,
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        )
        .expect("Writing into string");
        if body.len() > MAX_SOURCE {
            return Err(range("Form data size limit"));
        }
    }
    write!(body, "--{boundary}--\r\n").expect("Writing into string");
    Ok(body.into_bytes())
}
pub(crate) fn body_bytes(v: &JsValue, headers: &mut Fields, c: &mut Context) -> JsResult<Vec<u8>> {
    if let Some(bytes) = web::bytes(v, c)? {
        return Ok(bytes);
    }
    if let Some(entries) = urls::form_pairs(v) {
        return multipart(entries, headers);
    }
    let typ = if urls::is_params(v) {
        "application/x-www-form-urlencoded;charset=UTF-8"
    } else {
        "text/plain;charset=UTF-8"
    };
    headers.entry("content-type".into()).or_insert(typ.into());
    Ok(text(v, c)?.into_bytes())
}
use network::{Exchange, Network, Reply, Request};
#[cfg(test)]
#[path = "../tests/support/tls.rs"]
mod tls_tests;
impl Runtime {
    pub fn set_network_enabled(&mut self, enabled: bool) {
        self.state
            .sockets
            .replace(enabled.then(|| socket::Sockets::new(self.state.base.clone()).transport()));
        self.state
            .network
            .replace(enabled.then(|| Network::new(self.state.base.clone()).transport()));
    }
    pub fn network_enabled(&self) -> bool {
        self.state.network.borrow().is_some()
    }
    pub fn set_transport(&mut self, transport: Option<Exchange>) {
        self.state.sockets.take();
        self.state.network.replace(transport);
    }
    pub fn set_socket_transport(&mut self, transport: Option<socket::Exchange>) {
        self.state.sockets.replace(transport);
    }
}

#[derive(Debug, Trace, Finalize, JsData)]
struct NativeRequest {
    #[unsafe_ignore_trace]
    url: Url,
    #[unsafe_ignore_trace]
    request: Request,
    signal: Option<JsObject>,
    headers: JsObject,
    used: bool,
}
pub(crate) fn as_request(
    url: Url,
    request: Request,
    signal: Option<JsObject>,
    c: &Context,
) -> JsValue {
    let headers = instance("Headers", Headers(request.headers.clone()), c);
    instance(
        "Request",
        NativeRequest {
            url,
            request,
            signal,
            headers,
            used: false,
        },
        c,
    )
    .into()
}
fn request_api(k: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    if k == "Request" {
        let (url, request, signal) = parse_request(a, c)?;
        return Ok(as_request(url, request, signal, c));
    }
    let obj = obj(t)?;
    let (url, request, signal, headers, used) = {
        let mut r = obj
            .downcast_mut::<NativeRequest>()
            .ok_or_else(|| typ("Expected Request"))?;
        let used = r.used;
        if matches!(k, "text" | "json" | "bytes" | "arrayBuffer") && !r.request.body.is_empty() {
            r.used = true
        }
        (
            r.url.clone(),
            r.request.clone(),
            r.signal.clone(),
            r.headers.clone(),
            used,
        )
    };
    Ok(match k {
        "url" => js(url.as_str()),
        "method" => js(&request.method),
        "mode" => js(&request.mode),
        "credentials" => js(&request.credentials),
        "redirect" => js(&request.redirect),
        "cache" => js(&request.cache),
        "headers" => headers.into(),
        "bodyUsed" => used.into(),
        "signal" => signal.map(JsValue::from).unwrap_or_else(JsValue::null),
        "clone" => {
            if used {
                return Err(typ("Request already consumed"));
            }
            let mut copy = request;
            copy.headers = read_headers(&headers.into(), c)?;
            as_request(url, copy, signal, c)
        }
        _ => {
            let temp = instance(
                "Response",
                Response {
                    stream: None,
                    headers,
                    has_body: !request.body.is_empty(),
                    used,
                    body: request.body,
                    url: url.into(),
                    status: 200,
                    redirected: false,
                    kind: "basic".into(),
                    status_text: "OK".into(),
                },
                c,
            );
            return response(k, &temp.into(), a, c);
        }
    })
}
type Parsed = (Url, Request, Option<JsObject>);
fn parse_request(a: &[JsValue], c: &mut Context) -> JsResult<Parsed> {
    required(a, 1)?;
    let p = page(c);
    let input = a[0].as_object();
    let native = input
        .as_ref()
        .and_then(|x| x.downcast_ref::<NativeRequest>());
    let (mut url, mut request, mut signal) = if let Some(r) = native {
        if r.used {
            return Err(typ("Request already consumed"));
        }
        let mut req = r.request.clone();
        req.headers = r
            .headers
            .downcast_ref::<Headers>()
            .ok_or_else(|| typ("Invalid request headers"))?
            .0
            .clone();
        (r.url.clone(), req, r.signal.clone())
    } else {
        let raw = arg(a, 0, c)?;
        if raw.len() > MAX_SOURCE {
            return Err(range("URL size limit"));
        }
        (
            p.base_uri().join(&raw).map_err(|_| typ("Invalid URL"))?,
            Request::default(),
            None,
        )
    };
    url.set_fragment(None);
    if !matches!(url.scheme(), "data" | "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(typ("Invalid request URL"));
    }
    let opts = a.get_or_undefined(1);
    for (k, field) in [
        ("method", &mut request.method),
        ("redirect", &mut request.redirect),
        ("mode", &mut request.mode),
        ("credentials", &mut request.credentials),
        ("cache", &mut request.cache),
    ] {
        let v = value_opt(opts, k, c)?;
        if !v.is_undefined() {
            *field = text(&v, c)?
        }
    }
    request.method.make_ascii_uppercase();
    if !matches!(
        request.method.as_str(),
        "GET" | "HEAD" | "POST" | "PUT" | "DELETE" | "OPTIONS" | "PATCH"
    ) || !matches!(request.mode.as_str(), "cors" | "same-origin" | "no-cors")
        || !matches!(request.redirect.as_str(), "follow" | "manual" | "error")
        || !matches!(
            request.credentials.as_str(),
            "include" | "omit" | "same-origin"
        )
    {
        return Err(typ("Invalid request option"));
    }
    let sig = value_opt(opts, "signal", c)?;
    if !sig.is_undefined() {
        signal = events::as_signal(&sig)?
    }
    let headers = value_opt(opts, "headers", c)?;
    if !headers.is_undefined() {
        request.headers = read_headers(&headers, c)?
    }
    let body = value_opt(opts, "body", c)?;
    if !body.is_null_or_undefined() {
        if matches!(request.method.as_str(), "GET" | "HEAD") {
            return Err(typ("Unexpected request body"));
        }
        request.body = body_bytes(&body, &mut request.headers, c)?;
    }
    if matches!(request.method.as_str(), "GET" | "HEAD") && !request.body.is_empty() {
        return Err(typ("Unexpected request body"));
    }
    if request.body.len() > MAX_SOURCE
        || request.headers.len() > 128
        || request
            .headers
            .iter()
            .map(|(k, v)| k.len() + v.len())
            .sum::<usize>()
            > 32768
    {
        return Err(range("Request size limit"));
    }
    Ok((url, request, signal))
}
fn fetch(_: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let result = (|| -> Ret {
        let p = page(c);
        let (url, request, signal) = parse_request(a, c)?;
        if let Some(reason) = signal.as_ref().and_then(events::reason) {
            return Err(JsError::from_opaque(reason));
        }
        if let Some(o) = a[0].as_object()
            && let Some(mut r) = o.downcast_mut::<NativeRequest>()
            && !r.request.body.is_empty()
        {
            r.used = true;
        }
        let delay = p.resources.borrow().get(&url).map_or(0, |r| r.delay_ms);
        let (promise, fns) = JsPromise::new_pending(c);
        let item = Delivery {
            url,
            request,
            signal,
            resolve: fns.resolve,
            reject: fns.reject,
        };
        tasks::schedule(
            p.clock.get().saturating_add(delay),
            tasks::Action::Fetch(item),
            None,
            c,
        )?;
        Ok(promise.into())
    })();
    match result {
        Ok(v) => Ok(v),
        Err(e) => Ok(JsPromise::reject(e, c)?.into()),
    }
}
pub(crate) fn reply(p: &Page, url: &Url, request: Request) -> JsResult<Reply> {
    if url.scheme() == "data" {
        if request.method != "GET" {
            return Err(typ("Only GET for data URLs"));
        }
        let d = data_url::DataUrl::process(url.as_str()).map_err(|_| typ("Invalid data URL"))?;
        let (bytes, _) = d
            .decode_to_vec()
            .map_err(|_| typ("Invalid data URL body"))?;
        return Ok(Reply::new(200, d.mime_type().to_string(), bytes));
    }
    if matches!(request.method.as_str(), "GET" | "HEAD")
        && let Some(res) = p.resources.borrow().get(url)
    {
        return Ok(Reply::new(
            res.status,
            res.mime.clone(),
            res.body.as_bytes().to_vec(),
        ));
    }
    let transport = p
        .network
        .borrow()
        .clone()
        .ok_or_else(|| typ("Network disabled"))?;
    transport(url, request).map_err(typ)
}
pub(crate) fn from_reply(res: Reply, url: Url, head: bool, c: &Context) -> JsValue {
    let headers = instance("Headers", Headers(res.headers), c);
    let has_body = !head && !matches!(res.status, 0 | 204 | 205 | 304);
    instance(
        "Response",
        Response {
            stream: None,
            has_body,
            url: if res.url.is_empty() && res.status != 0 {
                url.into()
            } else {
                res.url
            },
            body: if has_body { res.body } else { vec![] },
            status: res.status,
            used: false,
            headers,
            kind: res.kind,
            redirected: res.redirected,
            status_text: res.status_text,
        },
        c,
    )
    .into()
}
pub(crate) fn mark_used(value: &JsValue) -> JsResult<()> {
    let o = obj(value)?;
    let mut r = o
        .downcast_mut::<Response>()
        .ok_or_else(|| typ("Expected Response"))?;
    if r.has_body {
        r.used = true
    }
    Ok(())
}
pub(crate) fn to_reply(value: &JsValue) -> JsResult<Reply> {
    let o = obj(value)?;
    let r = o
        .downcast_ref::<Response>()
        .ok_or_else(|| typ("Expected Response"))?;
    if r.used || locked(&r) {
        return Err(typ("Response body already consumed"));
    }
    let headers = r
        .headers
        .downcast_ref::<Headers>()
        .ok_or_else(|| typ("Expected Headers"))?
        .0
        .clone();
    Ok(Reply {
        headers,
        status: r.status,
        url: r.url.clone(),
        body: r.body.clone(),
        kind: r.kind.clone(),
        redirected: r.redirected,
        status_text: r.status_text.clone(),
    })
}
pub(crate) fn deliver(item: Delivery, c: &mut Context) -> JsResult<()> {
    let p = page(c);
    let head = item.request.method == "HEAD";
    let (f, value) = if let Some(reason) = item.signal.as_ref().and_then(events::reason) {
        (item.reject, reason)
    } else {
        match sw::intercept(&p, &item.url, item.request) {
            Ok(res) => (item.resolve, from_reply(res, item.url, head, c)),
            Err(e) => (item.reject, e.into_opaque(c)?),
        }
    };
    f.call(&JsValue::undefined(), &[value], c)?;
    Ok(())
}
pub(crate) fn install(c: &mut Context) -> JsResult<()> {
    let req = class("Request", None, Some((1, request_api)), c)?;
    access(
        &req,
        &[
            "url",
            "method",
            "mode",
            "redirect",
            "cache",
            "credentials",
            "headers",
            "signal",
            "bodyUsed",
        ],
        request_api,
        None,
        c,
    )?;
    methods(
        &req,
        &[
            ("clone", 0),
            ("text", 0),
            ("json", 0),
            ("arrayBuffer", 0),
            ("bytes", 0),
        ],
        request_api,
        c,
    )?;
    let h = class("Headers", None, Some((0, headers)), c)?;
    methods(
        &h,
        &[
            ("get", 1),
            ("has", 1),
            ("set", 2),
            ("append", 2),
            ("delete", 1),
            ("forEach", 1),
            ("entries", 0),
            ("keys", 0),
            ("values", 0),
        ],
        headers,
        c,
    )?;
    h.create_data_property_or_throw(JsSymbol::iterator(), h.get(js_string!("entries"), c)?, c)?;
    let stream = class("ReadableStream", None, None, c)?;
    access(&stream, &["locked"], stream_api, None, c)?;
    methods(&stream, &[("getReader", 0), ("cancel", 0)], stream_api, c)?;
    let reader = class("ReadableStreamDefaultReader", None, None, c)?;
    methods(
        &reader,
        &[("read", 0), ("releaseLock", 0), ("cancel", 0)],
        stream_api,
        c,
    )?;
    let r = class("Response", None, Some((0, response)), c)?;
    access(
        &r,
        &[
            "status",
            "body",
            "ok",
            "bodyUsed",
            "url",
            "headers",
            "redirected",
            "type",
            "statusText",
        ],
        response,
        None,
        c,
    )?;
    methods(
        &r,
        &[
            ("clone", 0),
            ("text", 0),
            ("json", 0),
            ("arrayBuffer", 0),
            ("bytes", 0),
        ],
        response,
        c,
    )?;
    let ctor = obj(&r.get(js_string!("constructor"), c)?)?;
    method(
        &ctor,
        "json",
        1,
        |t, a, c| response("staticJson", t, a, c),
        c,
    )?;
    methods(&ctor, &[("redirect", 1), ("error", 0)], response_static, c)?;
    method(&c.global_object(), "fetch", 1, fetch, c)
}

#[derive(Debug, Trace, Finalize, JsData)]
struct Stream {
    owner: JsObject,
    pos: usize,
    locked: bool,
}
#[derive(Debug, Trace, Finalize, JsData)]
struct Reader(Option<JsObject>);
fn locked(r: &Response) -> bool {
    r.stream
        .as_ref()
        .is_some_and(|s| s.downcast_ref::<Stream>().is_some_and(|s| s.locked))
}
fn stream_api(k: &str, t: &JsValue, _: &[JsValue], c: &mut Context) -> Ret {
    let o = obj(t)?;
    let stream = if let Some(mut reader) = o.downcast_mut::<Reader>() {
        if k == "releaseLock" {
            if let Some(s) = reader.0.take() {
                s.downcast_mut::<Stream>().unwrap().locked = false
            }
            return void();
        }
        let Some(stream) = reader.0.clone() else {
            return sw::promise(Err(typ("Reader has been released")), c);
        };
        stream
    } else {
        o.clone()
    };
    let mut s = stream
        .downcast_mut::<Stream>()
        .ok_or_else(|| typ("Expected stream"))?;
    if k == "locked" {
        return Ok(s.locked.into());
    }
    if k == "getReader" {
        if s.locked {
            return Err(typ("Body is locked"));
        }
        s.locked = true;
        return Ok(instance(
            "ReadableStreamDefaultReader",
            Reader(Some(stream.clone())),
            c,
        )
        .into());
    }
    if s.locked && o == stream {
        return sw::promise(Err(typ("Body is locked")), c);
    }
    let owner = s.owner.clone();
    let mut r = owner
        .downcast_mut::<Response>()
        .ok_or_else(|| typ("Missing stream source"))?;
    r.used = true;
    if k == "cancel" {
        s.pos = r.body.len();
        return sw::promise(void(), c);
    }
    let start = s.pos;
    s.pos = (start + 16384).min(r.body.len());
    let done = s.pos == start;
    let bytes = r.body[start..s.pos].to_vec();
    drop(r);
    drop(s);
    let result = JsObject::with_object_proto(c.intrinsics());
    field(&result, "done", done, c)?;
    let value = if done {
        JsValue::undefined()
    } else {
        JsUint8Array::from_iter(bytes, c)?.into()
    };
    field(&result, "value", value, c)?;
    sw::promise(Ok(result.into()), c)
}
fn response_static(k: &str, _: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let (status, headers) = if k == "error" {
        (0, Fields::new())
    } else {
        required(a, 1)?;
        let code = if a.get_or_undefined(1).is_undefined() {
            302
        } else {
            a[1].to_u32(c)?
        };
        if !matches!(code, 301 | 302 | 303 | 307 | 308) {
            return Err(range("Invalid redirect code"));
        }
        let url = page(c)
            .base_uri()
            .join(&arg(a, 0, c)?)
            .map_err(|_| typ("Invalid URL"))?;
        (code as u16, Fields::from([("location".into(), url.into())]))
    };
    let headers = instance("Headers", Headers(headers), c);
    Ok(instance(
        "Response",
        Response {
            stream: None,
            has_body: false,
            kind: if status == 0 { "error" } else { "default" }.into(),
            redirected: false,
            status_text: String::new(),
            body: vec![],
            url: String::new(),
            status,
            used: false,
            headers,
        },
        c,
    )
    .into())
}
