//! Shadow trees share the document arena but never become light DOM children.
use super::*;
#[derive(Clone, Copy)]
pub(crate) struct Root {
    pub host: NodeId,
    pub closed: bool,
    delegates: bool,
}
#[derive(Default)]
pub(crate) struct Trees {
    roots: RefCell<HashMap<NodeId, Root>>,
    hosts: RefCell<HashMap<NodeId, NodeId>>,
    assignments: RefCell<HashMap<NodeId, Vec<NodeId>>>,
    pub pending: RefCell<Vec<NodeId>>,
}
pub(crate) fn info(p: &Page, id: NodeId) -> Option<Root> {
    p.shadow.roots.borrow().get(&id).copied()
}
pub(crate) fn root(p: &Page, id: NodeId) -> NodeId {
    p.node(id).ancestors_it(None).last().map_or(id, |v| v.id)
}
pub(crate) fn parent(p: &Page, id: NodeId) -> Option<NodeId> {
    p.node(id)
        .parent()
        .map(|n| n.id)
        .or_else(|| info(p, id).map(|r| r.host))
}
pub(crate) fn composed_root(p: &Page, mut id: NodeId) -> NodeId {
    loop {
        let r = root(p, id);
        match info(p, r) {
            Some(tree) => id = tree.host,
            None => return r,
        }
    }
}
pub(crate) fn inside(p: &Page, mut id: NodeId, r: NodeId) -> bool {
    loop {
        let top = root(p, id);
        if top == r {
            return true;
        }
        match info(p, top) {
            Some(tree) => id = tree.host,
            None => return false,
        }
    }
}
pub(crate) fn retarget(p: &Page, mut id: NodeId, viewer: NodeId) -> NodeId {
    loop {
        let r = root(p, id);
        if let Some(tree) = info(p, r)
            && !inside(p, viewer, r)
        {
            id = tree.host
        } else {
            return id;
        }
    }
}
pub(crate) fn visible(p: &Page, mut id: NodeId, viewer: NodeId) -> bool {
    loop {
        let r = root(p, id);
        let Some(tree) = info(p, r) else { return true };
        if tree.closed && !inside(p, viewer, r) {
            return false;
        }
        id = tree.host
    }
}
fn attach(t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    required(a, 1)?;
    let p = page(c);
    let host = dom::id(t)?;
    let node = p.node(host);
    let name = node
        .qual_name_ref()
        .ok_or_else(|| typ("Expected element"))?
        .clone();
    let tag: &str = name.local.as_ref();
    let mode = text(&value_opt(&a[0], "mode", c)?, c)?;
    let delegates = bool_opt(&a[0], "delegatesFocus", c)?;
    if !matches!(mode.as_str(), "open" | "closed") {
        return Err(typ("Expected open or closed mode"));
    }
    if &*name.ns != "http://www.w3.org/1999/xhtml"
        || !(matches!(
            tag,
            "article"
                | "aside"
                | "blockquote"
                | "body"
                | "div"
                | "footer"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "header"
                | "main"
                | "nav"
                | "p"
                | "section"
                | "span"
        ) || tag.contains('-'))
        || p.shadow.hosts.borrow().contains_key(&host)
    {
        return Err(err(
            "NotSupportedError",
            "Unsupported host or shadow root already present",
            c,
        ));
    }
    if p.doc.tree.len() >= MAX_NODES {
        return Err(range("Node limit"));
    }
    let id = p.doc.tree.create_node(NodeData::Fragment);
    p.shadow.roots.borrow_mut().insert(
        id,
        Root {
            host,
            closed: mode == "closed",
            delegates,
        },
    );
    p.shadow.hosts.borrow_mut().insert(host, id);
    Ok(dom::wrap(id, c).into())
}
fn slotable(n: NodeRef<'_>) -> bool {
    n.is_element() || n.is_text()
}
pub(crate) fn assigned(p: &Page, id: NodeId) -> Option<NodeId> {
    let n = p.node(id);
    if !slotable(n) {
        return None;
    }
    let host = n.parent()?.id;
    let tree = *p.shadow.hosts.borrow().get(&host)?;
    let name = n.attr("slot").unwrap_or_default();
    p.node(tree)
        .descendants_it()
        .find(|s| s.has_name("slot") && s.attr("name").unwrap_or_default() == name)
        .map(|s| s.id)
}
fn members(
    p: &Page,
    slot: NodeId,
    flatten: bool,
    depth: u32,
    out: &mut Vec<NodeId>,
) -> JsResult<()> {
    if depth > 96 {
        return Err(range("Nested slot limit"));
    }
    if info(p, root(p, slot)).is_none() {
        return Ok(());
    }
    let mut list = p
        .shadow
        .assignments
        .borrow()
        .get(&slot)
        .cloned()
        .unwrap_or_default();
    if flatten && list.is_empty() {
        list = p
            .node(slot)
            .children_it(false)
            .filter(|n| slotable(*n))
            .map(|n| n.id)
            .collect();
    }
    for id in list {
        if flatten && p.node(id).has_name("slot") && info(p, root(p, id)).is_some() {
            members(p, id, true, depth + 1, out)?
        } else {
            out.push(id)
        }
    }
    Ok(())
}
fn slots(k: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    let id = dom::id(t)?;
    let mut list = vec![];
    members(
        &p,
        id,
        bool_opt(a.get_or_undefined(0), "flatten", c)?,
        0,
        &mut list,
    )?;
    Ok(array(
        list.into_iter()
            .filter(|id| k == "assignedNodes" || p.node(*id).is_element())
            .map(|id| dom::wrap(id, c).into())
            .collect::<Vec<_>>(),
        c,
    ))
}
// Coalesce slot changes in the same microtask checkpoint as mutation observers.
pub(crate) fn update(p: &Page, target: NodeId) -> bool {
    if p.shadow.hosts.borrow().is_empty() {
        return false;
    }
    let mut changed = vec![];
    let mut new = HashMap::<NodeId, Vec<NodeId>>::new();
    for (&host, &tree) in p.shadow.hosts.borrow().iter() {
        let mut first = HashMap::new();
        for s in p.node(tree).descendants_it().filter(|x| x.has_name("slot")) {
            first
                .entry(s.attr("name").unwrap_or_default().to_string())
                .or_insert(s.id);
        }
        for n in p.node(host).children_it(false).filter(|n| slotable(*n)) {
            if let Some(s) = first.get(n.attr("slot").unwrap_or_default().as_ref() as &str) {
                new.entry(*s).or_default().push(n.id)
            }
        }
    }
    let old = p.shadow.assignments.replace(new);
    let latest = p.shadow.assignments.borrow();
    for id in old.keys().chain(latest.keys()) {
        if old.get(id) != latest.get(id) {
            changed.push(*id)
        }
    }
    if p.node(target).has_name("slot")
        && info(p, root(p, target)).is_some()
        && !latest.contains_key(&target)
    {
        changed.push(target)
    }
    let mut pending = p.shadow.pending.borrow_mut();
    for id in changed {
        if !pending.contains(&id) {
            pending.push(id)
        }
    }
    !pending.is_empty()
}
fn read(k: &str, t: &JsValue, _: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    let id = dom::id(t)?;
    let wrap = |id: Option<NodeId>| {
        id.map(|v| JsValue::from(dom::wrap(v, c)))
            .unwrap_or_else(JsValue::null)
    };
    if k == "shadowRoot" {
        let found = p.shadow.hosts.borrow().get(&id).copied();
        return Ok(wrap(
            found.filter(|r| info(&p, *r).is_some_and(|v| !v.closed)),
        ));
    }
    if k == "assignedSlot" {
        return Ok(wrap(
            assigned(&p, id).filter(|v| info(&p, root(&p, *v)).is_some_and(|r| !r.closed)),
        ));
    }
    let data = info(&p, id).ok_or_else(|| typ("Expected ShadowRoot"))?;
    Ok(match k {
        "host" => wrap(Some(data.host)),
        "mode" => js(if data.closed { "closed" } else { "open" }),
        "activeElement" => wrap(
            p.active
                .get()
                .filter(|n| inside(&p, *n, id))
                .map(|n| retarget(&p, n, id)),
        ),
        "slotAssignment" => js("named"),
        _ => data.delegates.into(),
    })
}
pub(crate) fn install(c: &mut Context) -> JsResult<JsObject> {
    let el = page(c).proto("Element");
    method(&el, "attachShadow", 1, attach, c)?;
    access(&el, &["shadowRoot", "assignedSlot"], read, None, c)?;
    let slot = class("HTMLSlotElement", Some("HTMLElement"), None, c)?;
    methods(
        &slot,
        &[("assignedNodes", 0), ("assignedElements", 0)],
        slots,
        c,
    )?;
    let root = class("ShadowRoot", Some("DocumentFragment"), None, c)?;
    access(
        &root,
        &[
            "host",
            "mode",
            "delegatesFocus",
            "activeElement",
            "slotAssignment",
        ],
        read,
        None,
        c,
    )?;
    Ok(root)
}
pub(crate) fn text_slot(c: &mut Context) -> JsResult<()> {
    access(&page(c).proto("Text"), &["assignedSlot"], read, None, c)
}
