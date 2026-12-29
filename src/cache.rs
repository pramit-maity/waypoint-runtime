//! Bounded, origin-local CacheStorage for one document and its worker.
use super::*;
use network::{Reply, Request};
type Entries = Vec<(String, Vec<(Url, Reply)>)>;
#[derive(Default, Clone)]
pub(crate) struct Store(Rc<RefCell<Entries>>);
#[derive(Debug, Trace, Finalize, JsData)]
#[boa_gc(unsafe_empty_trace)]
struct Cache(String);
fn key(v: &JsValue, p: &Page, c: &mut Context) -> JsResult<Url> {
    let spec = if let Some(o) = v.as_object()
        && o.has_property(js_string!("url"), c)?
    {
        if text(&o.get(js_string!("method"), c)?, c)? != "GET" {
            return Err(typ("Expected GET"));
        }
        text(&o.get(js_string!("url"), c)?, c)?
    } else {
        text(v, c)?
    };
    p.resolve(&spec).map_err(typ)
}
fn perform(k: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    let storage = &p.sw.store.0;
    let name = t
        .as_object()
        .and_then(|o| o.downcast_ref::<Cache>().map(|v| v.0.clone()));
    if k == "keys" {
        let mut values = vec![];
        for (n, list) in storage.borrow().iter() {
            match &name {
                None => values.push(js(n)),
                Some(which) if n == which => {
                    for (url, _) in list {
                        values.push(fetch::as_request(url.clone(), Request::default(), None, c))
                    }
                }
                _ => {}
            }
        }
        return Ok(array(values, c));
    }
    required(a, 1)?;
    if name.is_none() && k != "match" {
        let n = arg(a, 0, c)?;
        let mut storage = storage.borrow_mut();
        let index = storage.iter().position(|(name, _)| name == &n);
        match k {
            "has" => return Ok(index.is_some().into()),
            "delete" => {
                if let Some(i) = index {
                    storage.remove(i);
                }
                return Ok(index.is_some().into());
            }
            _ => {
                if index.is_none() {
                    if storage.len() >= 32 || n.len() > 1024 {
                        return Err(range("Cache limit"));
                    }
                    storage.push((n.clone(), vec![]))
                }
                return Ok(instance("Cache", Cache(n), c).into());
            }
        }
    }
    if matches!(k, "match" | "delete") {
        let url = key(&a[0], &p, c)?;
        let ignore = bool_opt(a.get_or_undefined(1), "ignoreSearch", c)?;
        let mut storage = storage.borrow_mut();
        for (n, list) in storage.iter_mut() {
            if name.as_ref().is_some_and(|s| s != n) {
                continue;
            }
            if let Some(i) = list
                .iter()
                .position(|(u, _)| *u == url || ignore && u.path() == url.path())
            {
                if k == "delete" {
                    list.remove(i);
                    return Ok(true.into());
                }
                let reply = list[i].1.clone();
                drop(storage);
                return Ok(fetch::from_reply(reply, url, false, c));
            }
        }
        return if k == "delete" {
            Ok(false.into())
        } else {
            void()
        };
    }
    let mut incoming = vec![];
    if k == "put" {
        required(a, 2)?;
        let url = key(&a[0], &p, c)?;
        let res = fetch::to_reply(&a[1])?;
        incoming.push((url, res))
    } else {
        let values = if k == "addAll" {
            let list = JsArray::from_object(obj(&a[0])?)?;
            let n = list.length(c)?;
            if n > 128 {
                return Err(range("Cache limit"));
            }
            (0..n)
                .map(|i| list.get(i, c))
                .collect::<JsResult<Vec<_>>>()?
        } else {
            vec![a[0].clone()]
        };
        let mut bytes = 0;
        for v in values {
            let url = key(&v, &p, c)?;
            if incoming.iter().any(|(u, _)| u == &url) {
                return Err(err("InvalidStateError", "Duplicate request", c));
            }
            let res = fetch::reply(&p, &url, Request::default())?;
            if !(200..300).contains(&res.status) {
                return Err(typ("Cache fill failed"));
            }
            bytes += res.body.len();
            if bytes > 16 * MAX_SOURCE / 4 {
                return Err(range("Cache budget"));
            }
            incoming.push((url, res))
        }
    }
    let mut next = storage.borrow().clone();
    let (_, list) = next
        .iter_mut()
        .find(|(n, _)| Some(n) == name.as_ref())
        .ok_or_else(|| typ("Cache was deleted"))?;
    for (url, res) in incoming {
        if res.status == 206
            || res
                .headers
                .get("vary")
                .is_some_and(|v| v.split(',').any(|s| s.trim() == "*"))
        {
            return Err(typ("Uncacheable response"));
        }
        list.retain(|(key, _)| *key != url);
        list.push((url, res));
    }
    if next.iter().map(|(_, v)| v.len()).sum::<usize>() > 128
        || next
            .iter()
            .flat_map(|(_, v)| v)
            .map(|(key, res)| {
                key.as_str().len()
                    + res.body.len()
                    + res
                        .headers
                        .iter()
                        .map(|(k, v)| k.len() + v.len())
                        .sum::<usize>()
            })
            .sum::<usize>()
            > 16 * 1024 * 1024
    {
        return Err(err("QuotaExceededError", "Cache budget", c));
    }
    storage.replace(next);
    if k == "put" {
        fetch::mark_used(&a[1])?
    }
    void()
}
fn operation(k: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let result = perform(k, t, a, c);
    sw::promise(result, c)
}
pub(crate) fn install(c: &mut Context) -> JsResult<()> {
    let cache = class("Cache", None, None, c)?;
    methods(
        &cache,
        &[
            ("match", 1),
            ("add", 1),
            ("addAll", 1),
            ("put", 2),
            ("delete", 1),
            ("keys", 0),
        ],
        operation,
        c,
    )?;
    let storage = class("CacheStorage", None, None, c)?;
    methods(
        &storage,
        &[
            ("open", 1),
            ("has", 1),
            ("delete", 1),
            ("match", 1),
            ("keys", 0),
        ],
        operation,
        c,
    )?;
    define(
        &c.global_object(),
        "caches",
        instance("CacheStorage", (), c),
        false,
        c,
    )
}
