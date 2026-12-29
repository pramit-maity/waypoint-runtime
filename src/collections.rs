use super::*;
#[derive(Debug, Trace, Finalize, JsData)]
#[boa_gc(unsafe_empty_trace)]
struct Collection {
    root: NodeId,
    kind: &'static str,
    filter: String,
    revision: Cell<u64>,
    ids: RefCell<Vec<NodeId>>,
}
impl Collection {
    fn refresh(&self, p: &Page) {
        if self.kind == "static" || self.revision.get() == p.revision.get() {
            return;
        }
        let n = p.node(self.root);
        let mut ids = self.ids.borrow_mut();
        ids.clear();
        match self.kind {
            "formElements" => ids.extend(forms::controls(n).into_iter().map(|e| e.id)),
            "childNodes" => ids.extend(n.children_it(false).map(|n| n.id)),
            "children" => ids.extend(
                n.children_it(false)
                    .filter(NodeRef::is_element)
                    .map(|n| n.id),
            ),
            "getElementsByClassName" => {
                let keys = self.filter.split_ascii_whitespace().collect::<Vec<_>>();
                if !keys.is_empty() {
                    ids.extend(
                        n.descendants_it()
                            .filter(|n| n.is_element() && keys.iter().all(|k| n.has_class(k)))
                            .map(|n| n.id),
                    )
                }
            }
            _ => ids.extend(
                n.descendants_it()
                    .filter(|n| {
                        n.is_element()
                            && (self.filter == "*"
                                || n.node_name()
                                    .is_some_and(|s| s.eq_ignore_ascii_case(&self.filter)))
                    })
                    .map(|n| n.id),
            ),
        }
        self.revision.set(p.revision.get());
    }
}
fn lookup(a: &[JsValue], c: &mut Context) -> JsResult<Option<JsValue>> {
    let Some(key) = a[1].as_string() else {
        return Ok(None);
    };
    let key = key.to_std_string_escaped();
    let target = obj(&a[0])?;
    let data = target
        .downcast_ref::<Collection>()
        .ok_or_else(|| typ("Invalid collection"))?;
    data.refresh(&page(c));
    let ids = data.ids.borrow();
    if key == "length" {
        return Ok(Some(ids.len().into()));
    }
    Ok(key
        .parse::<usize>()
        .ok()
        .filter(|i| i.to_string() == key)
        .and_then(|i| ids.get(i))
        .map(|id| dom::wrap(*id, c).into()))
}
fn build(data: Collection, c: &mut Context) -> Ret {
    let name = if matches!(data.kind, "static" | "childNodes") {
        "NodeList"
    } else {
        "HTMLCollection"
    };
    let v = JsProxy::builder(instance(name, data, c))
        .get(|_, a, c| {
            if let Some(v) = lookup(a, c)? {
                return Ok(v);
            }
            obj(&a[0])?.get(a[1].to_property_key(c)?, c)
        })
        .has(|_, a, c| {
            Ok((lookup(a, c)?.is_some()
                || obj(&a[0])?.has_property(a[1].to_property_key(c)?, c)?)
            .into())
        })
        .own_keys(|_, a, c| {
            let target = obj(&a[0])?;
            let data = target
                .downcast_ref::<Collection>()
                .ok_or_else(|| typ("Invalid collection"))?;
            data.refresh(&page(c));
            let len = data.ids.borrow().len();
            Ok(array((0..len).map(|i| js(i.to_string())), c))
        })
        .get_own_property_descriptor(|_, a, c| {
            let Some(value) = lookup(a, c)? else {
                return void();
            };
            if a[1].as_string().is_some_and(|s| s == js_string!("length")) {
                return void();
            }
            let d = JsObject::with_object_proto(c.intrinsics());
            field(&d, "value", value, c)?;
            field(&d, "enumerable", true, c)?;
            field(&d, "configurable", true, c)?;
            Ok(d.into())
        })
        .set(|_, _, _| Ok(false.into()))
        .build(c)?;
    Ok(JsObject::from(v).into())
}
pub(crate) fn list(nodes: impl IntoIterator<Item = NodeId>, c: &mut Context) -> Ret {
    build(
        Collection {
            root: page(c).root(),
            kind: "static",
            filter: String::new(),
            revision: Cell::new(0),
            ids: RefCell::new(nodes.into_iter().collect()),
        },
        c,
    )
}
pub(crate) fn live(root: NodeId, kind: &'static str, filter: String, c: &mut Context) -> Ret {
    let p = page(c);
    let cache = matches!(kind, "children" | "childNodes" | "formElements");
    if cache && let Some(v) = p.facades.borrow().get(&(root, kind)) {
        return Ok(v.clone().into());
    }
    let v = build(
        Collection {
            root,
            kind,
            filter,
            revision: Cell::new(0),
            ids: RefCell::default(),
        },
        c,
    )?;
    if cache {
        p.facades.borrow_mut().insert((root, kind), obj(&v)?);
    }
    Ok(v)
}
pub(crate) fn install(c: &mut Context) -> JsResult<()> {
    let arr = c.intrinsics().constructors().array().prototype();
    for name in ["NodeList", "HTMLCollection"] {
        let proto = class(name, None, None, c)?;
        method(
            &proto,
            "item",
            1,
            |t, a, c| {
                required(a, 1)?;
                let v = obj(t)?.get(a[0].to_u32(c)?, c)?;
                Ok(if v.is_undefined() { JsValue::null() } else { v })
            },
            c,
        )?;
        proto.create_data_property_or_throw(
            JsSymbol::iterator(),
            arr.get(JsSymbol::iterator(), c)?,
            c,
        )?;
        if name == "NodeList" {
            for key in ["entries", "keys", "values", "forEach"] {
                define(&proto, key, arr.get(JsString::from(key), c)?, true, c)?
            }
        } else {
            method(
                &proto,
                "namedItem",
                1,
                |t, a, c| {
                    required(a, 1)?;
                    let key = arg(a, 0, c)?;
                    let o = obj(t)?;
                    let len = o
                        .get(js_string!("length"), c)?
                        .to_u32(c)?
                        .min(MAX_NODES as u32);
                    if !key.is_empty() {
                        for i in 0..len {
                            let v = o.get(i, c)?;
                            let p = page(c);
                            let n = p.node(dom::id(&v)?);
                            if ["id", "name"]
                                .iter()
                                .any(|k| n.attr(k).is_some_and(|s| s.as_ref() == key))
                            {
                                return Ok(v);
                            }
                        }
                    }
                    Ok(JsValue::null())
                },
                c,
            )?
        }
    }
    Ok(())
}
