use super::*;
use url::{form_urlencoded, quirks as q};
type Shared = Rc<LiveUrl>;
type Pairs = Vec<(String, String)>;
#[derive(Debug)]
struct LiveUrl {
    url: RefCell<Url>,
    cache: RefCell<Option<Pairs>>,
}
impl LiveUrl {
    fn shared(url: Url) -> Shared {
        Rc::new(Self {
            url: RefCell::new(url),
            cache: RefCell::default(),
        })
    }
    fn borrow(&self) -> std::cell::Ref<'_, Url> {
        self.url.borrow()
    }
    fn borrow_mut(&self) -> std::cell::RefMut<'_, Url> {
        self.cache.replace(None);
        self.url.borrow_mut()
    }
    // Read the current pair without keeping any borrow across user callbacks.
    fn at(&self, i: usize) -> Option<(String, String)> {
        self.cache
            .borrow_mut()
            .get_or_insert_with(|| self.borrow().query_pairs().into_owned().collect())
            .get(i)
            .cloned()
    }
}
#[derive(Trace, Finalize, JsData, Debug)]
#[boa_gc(unsafe_empty_trace)]
struct Params(Shared);
#[derive(Trace, Finalize, JsData, Debug)]
#[boa_gc(unsafe_empty_trace)]
struct FormEntries(Shared);

fn form_data(_: &str, _: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let mut url = page(c).base.clone();
    url.set_query(None);
    url.query_pairs_mut().extend_pairs(forms::entries(a, c)?);
    Ok(instance("FormData", FormEntries(LiveUrl::shared(url)), c).into())
}
pub(crate) fn form_pairs(v: &JsValue) -> Option<Pairs> {
    let obj = v.as_object()?;
    let form = obj.downcast_ref::<FormEntries>()?;
    Some(form.0.borrow().query_pairs().into_owned().collect())
}
#[derive(Trace, Finalize, JsData, Debug)]
struct Address {
    #[unsafe_ignore_trace]
    value: Shared,
    params: JsObject,
    location: bool,
}
fn address(u: Url, location: bool, c: &Context) -> JsValue {
    let value = LiveUrl::shared(u);
    let params = instance("URLSearchParams", Params(value.clone()), c);
    instance(
        if location { "Location" } else { "URL" },
        Address {
            value,
            params,
            location,
        },
        c,
    )
    .into()
}
fn parse(name: &str, _: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    required(a, 1)?;
    let s = arg(a, 0, c)?;
    let result = if a.get_or_undefined(1).is_undefined() {
        Url::parse(&s)
    } else {
        Url::parse(&arg(a, 1, c)?).and_then(|base| base.join(&s))
    };
    match (name, result) {
        ("canParse", r) => Ok(r.is_ok().into()),
        (_, Ok(url)) => Ok(address(url, false, c)),
        ("parse", Err(_)) => Ok(JsValue::null()),
        _ => Err(typ("Invalid URL")),
    }
}
fn get(name: &str, t: &JsValue, _: &[JsValue], _: &mut Context) -> Ret {
    let obj = obj(t)?;
    let value = obj
        .downcast_ref::<Address>()
        .ok_or_else(|| typ("Invalid URL"))?;
    let u = value.value.borrow();
    Ok(match name {
        "origin" => js(q::origin(&u)),
        "protocol" => js(q::protocol(&u)),
        "username" => js(q::username(&u)),
        "password" => js(q::password(&u)),
        "host" => js(q::host(&u)),
        "hostname" => js(q::hostname(&u)),
        "port" => js(q::port(&u)),
        "pathname" => js(q::pathname(&u)),
        "search" => js(q::search(&u)),
        "hash" => js(q::hash(&u)),
        "searchParams" => value.params.clone().into(),
        _ => js(u.as_str()),
    })
}
// Only the browser may act on this request. Workers never load a top-level page.
pub(crate) fn request(k: &str, _: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    let mut u = p.base.clone();
    match k {
        "reload" => {}
        "hash" => q::set_hash(&mut u, &arg(a, 0, c)?),
        "search" => q::set_search(&mut u, &arg(a, 0, c)?),
        "pathname" => q::set_pathname(&mut u, &arg(a, 0, c)?),
        "assign" | "replace" | "href" | "location" => {
            required(a, 1)?;
            u = p
                .base_uri()
                .join(&arg(a, 0, c)?)
                .map_err(|_| typ("Invalid navigation URL"))?;
        }
        _ => return Err(typ("Unsupported location property")),
    }
    if u.origin() != p.base.origin()
        || !u.username().is_empty()
        || u.password().is_some()
        || u.as_str().len() > 8192
    {
        return Err(typ("Only same-origin navigation is supported"));
    }
    *p.navigation.borrow_mut() = Some(u.into());
    void()
}
fn current_location(_: &str, _: &JsValue, _: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    let key = (p.root(), "Location");
    if let Some(o) = p.facades.borrow().get(&key) {
        return Ok(o.clone().into());
    }
    let value = address(p.base.clone(), true, c);
    p.facades.borrow_mut().insert(key, obj(&value)?);
    Ok(value)
}
fn set(k: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let s = arg(a, 0, c)?;
    let obj = obj(t)?;
    let value = obj
        .downcast_ref::<Address>()
        .ok_or_else(|| typ("Invalid URL"))?;
    if value.location {
        return request(k, t, a, c);
    }
    let mut u = value.value.borrow_mut();
    match k {
        "href" => q::set_href(&mut u, &s).map_err(|_| typ("Invalid URL"))?,
        "protocol" => {
            let _ = q::set_protocol(&mut u, &s);
        }
        "username" => {
            let _ = q::set_username(&mut u, &s);
        }
        "password" => {
            let _ = q::set_password(&mut u, &s);
        }
        "host" => {
            let _ = q::set_host(&mut u, &s);
        }
        "hostname" => {
            let _ = q::set_hostname(&mut u, &s);
        }
        "port" => {
            let _ = q::set_port(&mut u, &s);
        }
        "pathname" => q::set_pathname(&mut u, &s),
        "search" => q::set_search(&mut u, &s),
        "hash" => q::set_hash(&mut u, &s),
        _ => {}
    }
    void()
}
pub(crate) fn pairs(v: &JsValue, c: &mut Context) -> JsResult<Vec<(String, String)>> {
    let o = obj(v)?;
    let mut out = vec![];
    if o.is_array() {
        let a = JsArray::from_object(o)?;
        let len = a.length(c)?;
        if len > 100000 {
            return Err(range("Pair limit"));
        }
        for i in 0..len {
            let pair = JsArray::from_object(obj(&a.get(i, c)?)?)?;
            if pair.length(c)? != 2 {
                return Err(typ("Expected pair"));
            }
            out.push((text(&pair.get(0, c)?, c)?, text(&pair.get(1, c)?, c)?))
        }
    } else {
        // Use the intrinsic, even when a page has shadowed Object.keys.
        let names = boa_engine::builtins::object::OrdinaryObject::keys(
            &JsValue::undefined(),
            std::slice::from_ref(v),
            c,
        )?;
        let names = JsArray::from_object(obj(&names)?)?;
        let len = names.length(c)?;
        if len > 100000 {
            return Err(range("Pair limit"));
        }
        for i in 0..len {
            let property = names.get(i, c)?.to_string(c)?;
            out.push((
                property.to_std_string_lossy(),
                text(&o.get(property, c)?, c)?,
            ));
        }
    }
    Ok(out)
}
pub(crate) fn is_params(v: &JsValue) -> bool {
    v.as_object().is_some_and(|o| o.is::<Params>())
}
fn create_params(_: &str, _: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let v = a.get_or_undefined(0);
    let mut u = page(c).base.clone();
    u.set_query(None);
    if let Some(o) = v.as_object() {
        if let Some(entries) = form_pairs(v) {
            u.query_pairs_mut().extend_pairs(entries);
        } else if o.is::<Params>() {
            let query = o
                .downcast_ref::<Params>()
                .expect("params")
                .0
                .borrow()
                .query()
                .map(String::from);
            u.set_query(query.as_deref())
        } else {
            u.query_pairs_mut().extend_pairs(pairs(v, c)?);
        }
    } else if !v.is_undefined() {
        let s = arg(a, 0, c)?;
        u.set_query(Some(s.strip_prefix('?').unwrap_or(&s)))
    }
    Ok(instance("URLSearchParams", Params(LiveUrl::shared(u)), c).into())
}
// A cursor keeps its index while mutations change the associated query.
#[derive(Debug, Trace, Finalize, JsData)]
#[boa_gc(unsafe_empty_trace)]
struct Cursor {
    url: Shared,
    position: Cell<usize>,
    kind: &'static str,
}
fn cursor_next(t: &JsValue, _: &[JsValue], c: &mut Context) -> Ret {
    let o = obj(t)?;
    let cursor = o
        .downcast_ref::<Cursor>()
        .ok_or_else(|| typ("Invalid iterator"))?;
    let i = cursor.position.get();
    let pair = cursor.url.at(i);
    let result = JsObject::with_object_proto(c.intrinsics());
    field(&result, "done", pair.is_none(), c)?;
    let value = if let Some((k, v)) = pair {
        cursor.position.set(i + 1);
        match cursor.kind {
            "keys" => js(k),
            "values" => js(v),
            _ => array([js(k), js(v)], c),
        }
    } else {
        cursor.position.set(usize::MAX);
        JsValue::undefined()
    };
    field(&result, "value", value, c)?;
    Ok(result.into())
}
fn params(name: &'static str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let o = obj(t)?;
    let (u, form) = if let Some(q) = o.downcast_ref::<Params>() {
        (q.0.clone(), false)
    } else if let Some(d) = o.downcast_ref::<FormEntries>() {
        (d.0.clone(), true)
    } else {
        return Err(typ("Expected URLSearchParams or FormData"));
    };
    let key = if matches!(name, "append" | "set" | "delete" | "has" | "get" | "getAll") {
        required(a, 1)?;
        arg(a, 0, c)?
    } else {
        String::new()
    };
    let val = if matches!(name, "append" | "set") {
        required(a, 2)?;
        Some(arg(a, 1, c)?)
    } else if !form && matches!(name, "delete" | "has") && !a.get_or_undefined(1).is_undefined() {
        Some(arg(a, 1, c)?)
    } else {
        None
    };
    let mut pairs: Vec<(String, String)> = u.borrow().query_pairs().into_owned().collect();
    let matches = |(k, v): &(String, String)| k == &key && val.as_ref().is_none_or(|s| s == v);
    match name {
        "size" => return Ok(pairs.len().into()),
        "has" => return Ok(pairs.iter().any(matches).into()),
        "get" => {
            return Ok(pairs
                .iter()
                .find(|p| matches(p))
                .map(|(_, v)| js(v))
                .unwrap_or_else(JsValue::null));
        }
        "getAll" => {
            return Ok(array(
                pairs.iter().filter(|p| matches(p)).map(|(_, v)| js(v)),
                c,
            ));
        }
        "delete" => pairs.retain(|p| !matches(p)),
        "set" => {
            let i = pairs
                .iter()
                .position(|(k, _)| k == &key)
                .unwrap_or(pairs.len());
            pairs.retain(|(k, _)| *k != key);
            pairs.insert(i, (key, val.unwrap()))
        }
        "append" => pairs.push((key, val.unwrap())),
        "sort" => pairs.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16())),
        "toString" => {
            return Ok(js(form_urlencoded::Serializer::new(String::new())
                .extend_pairs(pairs)
                .finish()));
        }
        "forEach" => {
            let f = a
                .get_or_undefined(0)
                .as_callable()
                .ok_or_else(|| typ("Expected callback"))?;
            for i in 0..=100000 {
                let item = u.at(i).map(|(k, v)| (js(k), js(v)));
                let Some((k, v)) = item else { return void() };
                if i == 100000 {
                    break;
                }
                f.call(a.get_or_undefined(1), &[v, k, t.clone()], c)?;
            }
            return Err(range("URL parameter iteration limit"));
        }
        _ => {
            let iter = JsObject::from_proto_and_data(
                Some(c.intrinsics().constructors().object().prototype()),
                Cursor {
                    url: u,
                    position: Cell::new(0),
                    kind: name,
                },
            )
            .upcast();
            method(&iter, "next", 0, cursor_next, c)?;
            iter.create_data_property_or_throw(
                JsSymbol::iterator(),
                fun(
                    "[Symbol.iterator]",
                    0,
                    NativeFunction::from_fn_ptr(|t, _, _| Ok(t.clone())),
                    c,
                ),
                c,
            )?;
            return Ok(iter.into());
        }
    }
    let mut url = u.borrow_mut();
    url.set_query(None);
    if !pairs.is_empty() {
        url.query_pairs_mut().extend_pairs(pairs);
    }
    void()
}
pub(crate) fn install(c: &mut Context) -> JsResult<()> {
    let w = c.global_object();
    let url = class("URL", None, Some((1, parse)), c)?;
    let loc = class("Location", None, None, c)?;
    let ctor = obj(&url.get(js_string!("constructor"), c)?)?;
    methods(&ctor, &[("canParse", 1), ("parse", 1)], parse, c)?;
    for (base, write) in [(&url, true), (&loc, false)] {
        access(base, &["origin"], get, None, c)?;
        access(
            base,
            &[
                "href", "protocol", "host", "hostname", "port", "pathname", "search", "hash",
            ],
            get,
            if write { Some(set) } else { Some(request) },
            c,
        )?;
        methods(base, &[("toString", 0)], get, c)?;
    }
    methods(
        &loc,
        &[("assign", 1), ("replace", 1), ("reload", 0)],
        request,
        c,
    )?;
    access(&url, &["username", "password"], get, Some(set), c)?;
    access(&url, &["searchParams"], get, None, c)?;
    methods(&url, &[("toJSON", 0)], get, c)?;
    let form = class("FormData", None, Some((0, form_data)), c)?;
    methods(
        &form,
        &[
            ("append", 2),
            ("delete", 1),
            ("get", 1),
            ("getAll", 1),
            ("has", 1),
            ("set", 2),
            ("keys", 0),
            ("values", 0),
            ("entries", 0),
            ("forEach", 1),
        ],
        params,
        c,
    )?;
    form.create_data_property_or_throw(
        JsSymbol::iterator(),
        form.get(js_string!("entries"), c)?,
        c,
    )?;
    let query = class("URLSearchParams", None, Some((0, create_params)), c)?;
    access(&query, &["size"], params, None, c)?;
    methods(
        &query,
        &[
            ("append", 2),
            ("delete", 1),
            ("get", 1),
            ("getAll", 1),
            ("has", 1),
            ("set", 2),
            ("sort", 0),
            ("toString", 0),
            ("keys", 0),
            ("values", 0),
            ("entries", 0),
            ("forEach", 1),
        ],
        params,
        c,
    )?;
    query.create_data_property_or_throw(
        JsSymbol::iterator(),
        query.get(js_string!("entries"), c)?,
        c,
    )?;
    let p = page(c);
    access(&w, &["location"], current_location, Some(request), c)?;
    define(&w, "origin", js(q::origin(&p.base)), false, c)
}
