use super::*;
use observer::{Change, change};
#[derive(Debug, Trace, Finalize, JsData)]
#[boa_gc(unsafe_empty_trace)]
struct Handle(NodeId);
pub(crate) fn id(v: &JsValue) -> JsResult<NodeId> {
    let o = obj(v)?;
    o.downcast_ref::<Handle>()
        .map(|x| x.0)
        .ok_or_else(|| typ("Expected a DOM node"))
}
pub(crate) fn wrap(id: NodeId, c: &Context) -> JsObject {
    let p = page(c);
    if let Some(w) = p.wrappers.borrow().get(&id) {
        return w.clone();
    }
    let n = p.node(id);
    let name = if n.is_document() {
        "Document"
    } else if n.is_element() {
        match n.qual_name_ref().as_deref().map(|name| &*name.ns) {
            Some("http://www.w3.org/2000/svg") => "SVGElement",
            Some("http://www.w3.org/1999/xhtml") if n.has_name("slot") => "HTMLSlotElement",
            Some("http://www.w3.org/1999/xhtml") if n.has_name("video") => "HTMLVideoElement",
            Some("http://www.w3.org/1999/xhtml") if n.has_name("audio") => "HTMLAudioElement",
            Some("http://www.w3.org/1999/xhtml") if n.has_name("source") => "HTMLSourceElement",
            Some("http://www.w3.org/1999/xhtml") => forms::interface(n),
            _ => "Element",
        }
    } else if n.is_text() {
        "Text"
    } else if shadow::info(&p, id).is_some() {
        "ShadowRoot"
    } else if n.is_fragment() {
        "DocumentFragment"
    } else if n.is_comment() {
        "Comment"
    } else {
        "Node"
    };
    let w = instance(name, Handle(id), c);
    p.wrappers.borrow_mut().insert(id, w.clone());
    w
}
fn optional(n: Option<NodeRef<'_>>, c: &Context) -> JsValue {
    n.map(|n| JsValue::from(wrap(n.id, c)))
        .unwrap_or_else(JsValue::null)
}
fn node_text(n: NodeRef<'_>) -> String {
    if n.is_comment() || n.is_text() {
        return n.query_or(String::new(), |node| match &node.data {
            NodeData::Text { contents } | NodeData::Comment { contents } => contents.to_string(),
            _ => String::new(),
        });
    }
    n.text().to_string()
}
fn children(n: NodeRef<'_>) -> Vec<NodeId> {
    n.children_it(false).map(|n| n.id).collect()
}
fn connected(n: NodeRef<'_>) -> bool {
    n.is_document() || n.ancestors_it(None).any(|a| a.is_document())
}
fn tag(n: NodeRef<'_>) -> String {
    n.node_name().unwrap_or_default().to_string()
}
fn reflect(name: &str) -> &str {
    match name {
        "className" => "class",
        "defaultMuted" => "muted",
        "htmlFor" => "for",
        _ => name,
    }
}
fn get(k: &'static str, t: &JsValue, _: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    let n = p.node(id(t)?);
    Ok(match k {
        "nodeType" => JsValue::from(if n.is_element() {
            1
        } else if n.is_text() {
            3
        } else if n.is_comment() {
            8
        } else if n.is_document() {
            9
        } else if n.is_doctype() {
            10
        } else {
            11
        }),
        "nodeName" | "tagName" => js(if n.is_document() {
            "#document".into()
        } else if n.is_text() {
            "#text".into()
        } else if n.is_comment() {
            "#comment".into()
        } else if n.is_doctype() {
            "html".into()
        } else if n.is_fragment() {
            "#document-fragment".into()
        } else {
            let name = n
                .qual_name_ref()
                .ok_or_else(|| typ("Missing element name"))?;
            let full = name
                .prefix
                .as_ref()
                .map(|s| format!("{}:{}", s, name.local))
                .unwrap_or_else(|| name.local.to_string());
            if &*name.ns == "http://www.w3.org/1999/xhtml" {
                full.to_ascii_uppercase()
            } else {
                full
            }
        }),
        "namespaceURI" => n
            .qual_name_ref()
            .filter(|v| !v.ns.is_empty())
            .map(|v| js(&*v.ns))
            .unwrap_or_else(JsValue::null),
        "prefix" => n
            .qual_name_ref()
            .and_then(|v| v.prefix.as_ref().map(|s| js(&**s)))
            .unwrap_or_else(JsValue::null),
        "localName" => js(tag(n)),
        "ownerDocument" => {
            if n.is_document() {
                JsValue::null()
            } else {
                wrap(p.root(), c).into()
            }
        }
        "baseURI" => js(p.base_uri().as_str()),
        "isConnected" => (shadow::composed_root(&p, n.id) == p.root()).into(),
        "parentNode" => optional(n.parent(), c),
        "parentElement" => optional(n.parent().filter(NodeRef::is_element), c),
        "firstChild" => optional(n.first_child(), c),
        "lastChild" => optional(n.last_child(), c),
        "previousSibling" => optional(n.prev_sibling(), c),
        "nextSibling" => optional(n.next_sibling(), c),
        "previousElementSibling" => optional(n.prev_element_sibling(), c),
        "nextElementSibling" => optional(n.next_element_sibling(), c),
        "firstElementChild" => optional(n.first_element_child(), c),
        "lastElementChild" => optional(n.children_it(true).find(NodeRef::is_element), c),
        "childElementCount" => n.element_children().len().into(),
        "children" | "childNodes" => return collections::live(n.id, k, String::new(), c),
        "textContent" if n.is_document() || n.is_doctype() => JsValue::null(),
        "nodeValue" if !n.is_text() && !n.is_comment() => JsValue::null(),
        "nodeValue" | "textContent" | "data" | "innerText" => js(node_text(n)),
        "innerHTML" => js(n.inner_html()),
        "outerHTML" => js(n.html()),
        "classList" | "style" | "dataset" => return attributes::facade(n.id, k, c),
        "disabled" | "hidden" | "required" | "multiple" | "readOnly" | "noValidate"
        | "formNoValidate" | "controls" | "autoplay" | "playsInline" | "loop" | "defaultMuted" => {
            n.has_attr(&reflect(k).to_ascii_lowercase()).into()
        }
        "href" | "src" | "poster" => js(n
            .attr(k)
            .map(|v| {
                p.base_uri()
                    .join(&v)
                    .map(|u| u.to_string())
                    .unwrap_or_else(|_| v.to_string())
            })
            .unwrap_or_default()),
        "value" if n.has_name("textarea") && !n.has_attr("value") => js(node_text(n)),
        _ => js(n.attr(reflect(k)).unwrap_or_default()),
    })
}
pub(crate) fn title(p: &Page) -> String {
    p.doc
        .select_single("title")
        .text()
        .split_ascii_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn doc_get(k: &str, t: &JsValue, _: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    if id(t)? != p.root() {
        return Err(typ("Expected Document"));
    }
    Ok(match k {
        "head" => optional(p.doc.head(), c),
        "body" => optional(p.doc.body(), c),
        "documentElement" => optional(p.doc.root().first_element_child(), c),
        "currentScript" => optional(p.current.get().map(|i| p.node(i)), c),
        "activeElement" => optional(
            p.active
                .get()
                .map(|id| p.node(shadow::retarget(&p, id, p.root())))
                .filter(|n| connected(*n))
                .or_else(|| p.doc.body()),
            c,
        ),
        "defaultView" => c.global_object().into(),
        "location" => c.global_object().get(js_string!("location"), c)?,
        "readyState" => js(p.ready.get()),
        "URL" | "documentURI" => js(p.base.as_str()),
        "title" => js(title(&p)),
        "cookie" => js(p
            .visible_cookies
            .borrow()
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; ")),
        "characterSet" => js("UTF-8"),
        "visibilityState" => js("visible"),
        "hidden" => false.into(),
        _ => JsValue::undefined(),
    })
}
fn attr_key(n: NodeRef<'_>, key: &str) -> String {
    if n.qual_name_ref()
        .is_some_and(|q| &*q.ns == "http://www.w3.org/1999/xhtml")
    {
        key.to_ascii_lowercase()
    } else {
        key.into()
    }
}
pub(crate) fn attr(
    n: NodeRef<'_>,
    key: &str,
    value: Option<&str>,
    c: &mut Context,
) -> JsResult<()> {
    let key = attr_key(n, key);
    if key.is_empty()
        || key
            .chars()
            .any(|ch| ch.is_ascii_whitespace() || "<>/=\"'\0".contains(ch))
    {
        return Err(err("InvalidCharacterError", "Invalid attribute name", c));
    }
    let old = n.attr(&key).map(|s| s.to_string());
    match value {
        Some(v) => n.set_attr(&key, v),
        None if old.is_some() => n.remove_attr(&key),
        None => return Ok(()),
    }
    change(n.id, Change::Attr(key, old), c)
}
fn room(p: &Page) -> JsResult<()> {
    if p.doc.tree.len() >= MAX_NODES {
        Err(range("DOM node limit"))
    } else {
        Ok(())
    }
}
fn set(k: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    let n = p.node(id(t)?);
    if k == "location" {
        return urls::request("assign", t, a, c);
    }
    if k == "cookie" {
        let raw = arg(a, 0, c)?;
        if raw.len() > 4096
            || raw.contains(['\r', '\n', '\0'])
            || p.document_writes.borrow().len() >= 32
        {
            return void();
        }
        let mut fields = raw.split(';');
        let Some((name, value)) = fields.next().unwrap_or_default().split_once('=') else {
            return void();
        };
        let name = name.trim();
        if name.is_empty() || name.contains(char::is_whitespace) {
            return void();
        }
        let mut deleting = false;
        for entry in fields {
            let entry = entry.trim();
            let (attr, val) = entry.split_once('=').unwrap_or((entry, ""));
            match attr.trim().to_ascii_lowercase().as_str() {
                "httponly" | "partitioned" | "domain" => return void(),
                "secure" if p.base.scheme() != "https" => return void(),
                "max-age" => deleting = val.trim().parse::<i64>().is_ok_and(|v| v <= 0),
                "path" if val.starts_with('/') && !p.base.path().starts_with(val) => return void(),
                _ => {}
            }
        }
        let mut visible = p.visible_cookies.borrow_mut();
        visible.retain(|(key, _)| key != name);
        if !deleting && visible.len() < 128 {
            visible.push((name.into(), value.trim().into()));
        }
        p.document_writes.borrow_mut().push(raw);
        return void();
    }
    let v = a.get_or_undefined(0);
    if matches!(
        k,
        "disabled"
            | "hidden"
            | "required"
            | "multiple"
            | "readOnly"
            | "noValidate"
            | "formNoValidate"
            | "controls"
            | "autoplay"
            | "playsInline"
            | "loop"
            | "defaultMuted"
    ) {
        attr(n, reflect(k), v.to_boolean().then_some(""), c)?;
        return void();
    }
    let s = if v.is_null() && matches!(k, "textContent" | "nodeValue" | "innerHTML") {
        String::new()
    } else {
        text(v, c)?
    };
    if s.len() > MAX_SOURCE {
        return Err(range("DOM string limit"));
    }
    match k {
        "outerHTML" => markup(n, k, &s, c)?,
        "nodeValue" if !n.is_text() && !n.is_comment() => {}
        "textContent" | "nodeValue" | "innerText" | "data" | "innerHTML" => {
            if n.is_document() || n.is_doctype() {
                return void();
            }
            if n.is_text() || n.is_comment() {
                let prev = node_text(n);
                n.update(|v| match &mut v.data {
                    NodeData::Text { contents } | NodeData::Comment { contents } => {
                        *contents = s.as_str().into()
                    }
                    _ => (),
                });
                change(n.id, Change::Text(prev), c)?;
            } else {
                room(&p)?;
                let old = children(n);
                if k == "innerHTML" {
                    let context = shadow::info(&p, n.id).map(|v| p.node(v.host)).unwrap_or(n);
                    let added = parse_markup(&p, context, &s)?;
                    n.remove_children();
                    for id in added {
                        n.append_child(&p.node(id))
                    }
                } else {
                    n.remove_children();
                    if !s.is_empty() {
                        n.append_child(&p.doc.tree.new_text(s.as_str()))
                    }
                }
                change(n.id, Change::Children(children(n), old, None, None), c)?;
            }
        }
        "title" if n.is_document() => {
            let title = if let Some(node) = p.doc.select_single("title").nodes().first() {
                *node
            } else {
                room(&p)?;
                let node = p.doc.tree.new_element("title");
                if let Some(head) = p.doc.head() {
                    head.append_child(&node);
                    change(
                        head.id,
                        Change::Children(
                            vec![node.id],
                            vec![],
                            node.prev_sibling().map(|x| x.id),
                            None,
                        ),
                        c,
                    )?
                }
                node
            };
            return set("textContent", &wrap(title.id, c).into(), &[js(s)], c);
        }
        _ => attr(n, reflect(k), Some(&s), c)?,
    }
    void()
}
// Validate context-specific fragments in an isolated tree before replacing children.
fn parse_markup(p: &Page, n: NodeRef<'_>, source: &str) -> JsResult<Vec<NodeId>> {
    use html5ever::{ParseOpts, tendril::TendrilSink, tree_builder::TreeBuilderOpts};
    let context = p
        .doc
        .tree
        .get_name(&n.id)
        .ok_or_else(|| typ("Missing HTML context"))?
        .clone();
    let fragment = html5ever::parse_fragment(
        Document::fragment_sink(),
        ParseOpts {
            tree_builder: TreeBuilderOpts {
                scripting_enabled: false,
                drop_doctype: true,
                ..Default::default()
            },
            ..Default::default()
        },
        context,
        Vec::new(),
        false,
    )
    .one(source);
    if p.doc.tree.len().saturating_add(fragment.tree.len()) > MAX_NODES {
        return Err(range("DOM node limit"));
    }
    let wrapper = fragment
        .root()
        .first_element_child()
        .ok_or_else(|| typ("Fragment missing root"))?;
    check_depth(wrapper, n.ancestors_it(None).count())?;
    let pending = wrapper
        .children()
        .into_iter()
        .map(|child| copy_tree(p, &fragment, child, true))
        .collect::<JsResult<Vec<_>>>()?;
    Ok(pending)
}
pub(crate) fn check_depth(root: NodeRef<'_>, depth: usize) -> JsResult<()> {
    let mut work = vec![(root, depth)];
    while let Some((node, d)) = work.pop() {
        if d > 512 {
            return Err(range("Maximum tree depth"));
        }
        work.extend(node.children_it(false).map(|child| (child, d + 1)));
    }
    Ok(())
}
fn copy_tree(p: &Page, source: &Document, root: NodeRef<'_>, deep: bool) -> JsResult<NodeId> {
    let mut result = None;
    let mut pending = vec![(root, None)];
    while let Some((from, parent)) = pending.pop() {
        room(p)?;
        let mut data = from
            .query(|v| v.data.clone())
            .ok_or_else(|| typ("Missing source node"))?;
        if let NodeData::Element(ref mut el) = data
            && let Some(id) = el.template_contents
        {
            if p.doc.tree.len() + 2 > MAX_NODES {
                return Err(range("DOM node limit"));
            }
            let dst = p.doc.tree.create_node(NodeData::Fragment);
            el.template_contents = Some(dst);
            if deep && let Some(contents) = source.tree.get(&id) {
                pending.extend(contents.children_it(true).map(|n| (n, Some(dst))));
            }
        }
        let id = p.doc.tree.create_node(data);
        if let Some(parent) = parent {
            p.node(parent).append_child(&p.node(id))
        } else {
            result = Some(id)
        }
        if deep {
            pending.extend(from.children_it(true).map(|child| (child, Some(id))))
        }
    }
    result.ok_or_else(|| typ("Missing source node"))
}
fn create(name: &str, s: &str, p: &Page, c: &mut Context) -> JsResult<NodeId> {
    room(p)?;
    Ok(match name {
        "createElement" => {
            if s.is_empty()
                || !s.starts_with(|ch: char| ch.is_alphabetic() || ch == '_' || ch == ':')
                || s.chars()
                    .any(|ch| !ch.is_alphanumeric() && !"_:.-".contains(ch))
            {
                return Err(err("InvalidCharacterError", "Invalid element name", c));
            }
            p.doc.tree.new_element(&s.to_ascii_lowercase()).id
        }
        "createDocumentFragment" => p.doc.tree.create_node(NodeData::Fragment),
        "createComment" => p
            .doc
            .tree
            .create_node(NodeData::Comment { contents: s.into() }),
        _ => p.doc.tree.new_text(s).id,
    })
}
fn query(name: &'static str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    let n = p.node(id(t)?);
    if name != "createDocumentFragment" {
        required(a, 1)?
    }
    let key = arg(a, 0, c)?;
    if name == "createElementNS" {
        required(a, 2)?;
        room(&p)?;
        let ns = if a[0].is_null_or_undefined() {
            ""
        } else {
            key.as_str()
        };
        let qualified = arg(a, 1, c)?;
        let (prefix, local) = qualified
            .split_once(':')
            .map_or((None, qualified.as_str()), |(x, y)| (Some(x), y));
        if local.is_empty()
            || qualified
                .chars()
                .any(|ch| ch.is_ascii_whitespace() || "<>/=".contains(ch))
        {
            return Err(err("InvalidCharacterError", "Invalid qualified name", c));
        }
        if prefix.is_some() && (ns.is_empty() || prefix == Some("") || local.contains(':'))
            || prefix == Some("xml") && ns != "http://www.w3.org/XML/1998/namespace"
        {
            return Err(err("NamespaceError", "Invalid namespace", c));
        }
        let q = html5ever::QualName::new(prefix.map(Into::into), ns.into(), local.into());
        return Ok(wrap(p.doc.tree.new_element_qualname(q).id, c).into());
    }
    if name.starts_with("create") {
        return Ok(wrap(create(name, &key, &p, c)?, c).into());
    }
    if name == "getElementById" {
        return Ok(optional(
            n.descendants_it().find(|e| {
                e.is_element() && !key.is_empty() && e.id_attr().is_some_and(|s| s.as_ref() == key)
            }),
            c,
        ));
    }
    if matches!(name, "getElementsByClassName" | "getElementsByTagName") {
        return collections::live(n.id, name, key, c);
    }
    let matcher = Matcher::new(&key).map_err(|_| err("SyntaxError", "Invalid CSS selector", c))?;
    let scope = if n.is_document() {
        n.first_element_child().unwrap_or(n)
    } else {
        n
    };
    if name == "matches" {
        return Ok(matcher.matches_in_scope(&n, &scope).into());
    }
    if name == "closest" {
        return Ok(optional(
            std::iter::once(n)
                .chain(n.ancestors_it(None))
                .find(|v| matcher.matches_in_scope(v, &scope)),
            c,
        ));
    }
    let mut it = n
        .descendants_it()
        .filter(|v| matcher.matches_in_scope(v, &scope));
    if name == "querySelector" {
        Ok(optional(it.next(), c))
    } else {
        collections::list(it.map(|v| v.id), c)
    }
}
fn detach(n: NodeRef<'_>, c: &mut Context) -> JsResult<()> {
    if let Some(parent) = n.parent() {
        let l = n.prev_sibling().map(|v| v.id);
        let r = n.next_sibling().map(|v| v.id);
        n.remove_from_parent();
        change(parent.id, Change::Children(vec![], vec![n.id], l, r), c)?
    }
    Ok(())
}
fn validate(n: NodeRef<'_>, item: NodeRef<'_>, c: &mut Context) -> JsResult<()> {
    let p = page(c);
    let mut ancestor = Some(n.id);
    while let Some(i) = ancestor {
        if i == item.id || shadow::root(&p, i) == item.id {
            return Err(err("HierarchyRequestError", "Shadow tree cycle", c));
        }
        ancestor = shadow::info(&p, shadow::root(&p, i)).map(|s| s.host);
        if ancestor.is_some_and(|a| p.node(a).ancestors_it(None).any(|n| n.id == item.id)) {
            return Err(err("HierarchyRequestError", "Shadow tree cycle", c));
        }
    }
    if shadow::info(&p, item.id).is_some()
        || !(n.is_element() || n.is_fragment())
        || item.is_document()
        || item.is_doctype()
        || n.id == item.id
        || n.ancestors_it(None).any(|v| v.id == item.id)
    {
        return Err(err("HierarchyRequestError", "Invalid tree insertion", c));
    }
    check_depth(
        item,
        n.ancestors_it(None).count() + usize::from(!item.is_fragment()),
    )
}
// A single DOM operation delivers one record for the destination. Source
// removals (including transfer from a DocumentFragment) have their own records.
#[derive(Clone, Copy)]
enum Placement {
    End,
    Start,
    Before(NodeId),
    Replace(NodeId),
    All,
}
fn splice(n: NodeRef<'_>, nodes: &[NodeId], mode: Placement, c: &mut Context) -> JsResult<()> {
    let p = page(c);
    if let Placement::Before(i) | Placement::Replace(i) = mode {
        if p.node(i).parent().map(|x| x.id) != Some(n.id) {
            return Err(err("NotFoundError", "Reference is not a child", c));
        }
        if nodes == [i] {
            return Ok(());
        }
    }
    for &id in nodes {
        validate(n, p.node(id), c)?
    }
    let mut expanded = Vec::new();
    for &id in nodes {
        let x = p.node(id);
        if x.is_fragment() {
            let moved = children(x);
            x.remove_children();
            expanded.extend_from_slice(&moved);
            if !moved.is_empty() {
                change(id, Change::Children(vec![], moved, None, None), c)?
            }
        } else {
            expanded.push(id)
        }
    }
    let mut seen = std::collections::HashSet::new();
    expanded.reverse();
    expanded.retain(|id| seen.insert(*id));
    expanded.reverse();
    for &id in &expanded {
        detach(p.node(id), c)?
    }
    let mut old = vec![];
    let before = match mode {
        Placement::End => None,
        Placement::Start => n.first_child(),
        Placement::Before(id) => Some(p.node(id)),
        Placement::Replace(id) => {
            let prior = p.node(id);
            let after = prior.next_sibling();
            prior.remove_from_parent();
            old.push(id);
            after
        }
        Placement::All => {
            old = children(n);
            n.remove_children();
            None
        }
    };
    let left = match before {
        Some(x) => x.prev_sibling(),
        None => n.last_child(),
    };
    for &id in &expanded {
        let x = p.node(id);
        if let Some(r) = before {
            r.insert_before(&x)
        } else {
            n.append_child(&x)
        }
    }
    change(
        n.id,
        Change::Children(expanded, old, left.map(|x| x.id), before.map(|x| x.id)),
        c,
    )
}
fn markup(n: NodeRef<'_>, position: &str, html: &str, c: &mut Context) -> JsResult<()> {
    let p = page(c);
    if html.len() > MAX_SOURCE {
        return Err(range("DOM string limit"));
    }
    let (target, mode) = match position {
        "afterbegin" => (n, Placement::Start),
        "beforeend" => (n, Placement::End),
        "beforebegin" | "afterend" | "outerHTML" => {
            let Some(parent) = n.parent() else {
                if position == "outerHTML" {
                    return Ok(());
                }
                return Err(err("NoModificationAllowedError", "Missing parent", c));
            };
            if parent.is_document() {
                return Err(err(
                    "NoModificationAllowedError",
                    "Cannot replace the root",
                    c,
                ));
            }
            (
                parent,
                match position {
                    "beforebegin" => Placement::Before(n.id),
                    "afterend" => n
                        .next_sibling()
                        .map_or(Placement::End, |x| Placement::Before(x.id)),
                    _ => Placement::Replace(n.id),
                },
            )
        }
        _ => return Err(err("SyntaxError", "Invalid insertion position", c)),
    };
    let context = if target.is_fragment() {
        p.doc.body().ok_or_else(|| typ("Missing body"))?
    } else {
        target
    };
    let added = parse_markup(&p, context, html)?;
    splice(target, &added, mode, c)
}
fn normalize(n: NodeRef<'_>, c: &mut Context) -> JsResult<()> {
    let mut todo = vec![n];
    while let Some(root) = todo.pop() {
        let mut prior = None;
        for x in root.children() {
            if x.is_text() {
                let txt = node_text(x);
                if txt.is_empty() {
                    detach(x, c)?;
                    continue;
                }
                if let Some(last) = prior {
                    let v = node_text(last) + &txt;
                    set("nodeValue", &wrap(last.id, c).into(), &[js(v)], c)?;
                    detach(x, c)?;
                } else {
                    prior = Some(x)
                }
            } else {
                prior = None;
                if x.is_element() {
                    todo.push(x)
                }
            }
        }
    }
    Ok(())
}
pub(crate) fn click(id: NodeId, c: &mut Context) -> JsResult<()> {
    let p = page(c);
    if forms::disabled(p.node(id)) || p.clicking.borrow().contains(&id) {
        return Ok(());
    }
    p.clicking.borrow_mut().push(id);
    let result = forms::activate(id, c);
    p.clicking.borrow_mut().pop();
    result.map(|_| ())
}
fn tree_op(k: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    let n = p.node(id(t)?);
    match k {
        "hasChildNodes" => return Ok(n.first_child().is_some().into()),
        "contains" => {
            let v = a.get_or_undefined(0);
            if v.is_null_or_undefined() {
                return Ok(false.into());
            }
            let x = p.node(id(v)?);
            return Ok((x.id == n.id || x.ancestors_it(None).any(|v| v.id == n.id)).into());
        }
        "getRootNode" => {
            return Ok(wrap(
                if bool_opt(a.get_or_undefined(0), "composed", c)? {
                    shadow::composed_root(&p, n.id)
                } else {
                    shadow::root(&p, n.id)
                },
                c,
            )
            .into());
        }
        "cloneNode" if shadow::info(&p, n.id).is_some() => {
            return Err(err("NotSupportedError", "Cannot clone a shadow root", c));
        }
        "remove" => detach(n, c)?,
        "appendChild" | "insertBefore" | "replaceChild" | "removeChild" => {
            required(
                a,
                if matches!(k, "insertBefore" | "replaceChild") {
                    2
                } else {
                    1
                },
            )?;
            let x = p.node(id(&a[0])?);
            if k == "removeChild" {
                if x.parent().map(|v| v.id) != Some(n.id) {
                    return Err(err("NotFoundError", "Not a child", c));
                }
                detach(x, c)?
            } else {
                let mode =
                    if k == "appendChild" || (k == "insertBefore" && a[1].is_null_or_undefined()) {
                        Placement::End
                    } else if k == "replaceChild" {
                        Placement::Replace(id(&a[1])?)
                    } else {
                        Placement::Before(id(&a[1])?)
                    };
                splice(n, &[x.id], mode, c)?;
                if k == "replaceChild" {
                    return Ok(a[1].clone());
                }
            }
            return Ok(a[0].clone());
        }
        "append" | "prepend" | "replaceChildren" => {
            let mut nodes = Vec::new();
            for value in a {
                let child = if let Ok(id) = id(value) {
                    p.node(id)
                } else {
                    p.node(create("text", &text(value, c)?, &p, c)?)
                };
                nodes.push(child.id);
            }
            splice(
                n,
                &nodes,
                match k {
                    "replaceChildren" => Placement::All,
                    "prepend" => Placement::Start,
                    _ => Placement::End,
                },
                c,
            )?
        }
        "normalize" => normalize(n, c)?,
        "insertAdjacentHTML" => {
            required(a, 2)?;
            markup(n, &arg(a, 0, c)?.to_ascii_lowercase(), &arg(a, 1, c)?, c)?
        }
        "cloneNode" => {
            if n.is_document() {
                return Err(err("NotSupportedError", "Cannot clone a document", c));
            }
            return Ok(wrap(
                copy_tree(&p, &p.doc, n, a.get_or_undefined(0).to_boolean())?,
                c,
            )
            .into());
        }
        "click" => click(n.id, c)?,
        "focus"
            if p.active.get() != Some(n.id)
                && shadow::composed_root(&p, n.id) == p.root()
                && !forms::disabled(n) =>
        {
            if let Some(old) = p.active.replace(Some(n.id)) {
                events::fire(wrap(old, c), "blur", false, false, c)?;
            }
            events::fire(obj(t)?, "focus", false, false, c)?;
        }
        "blur" if p.active.get() == Some(n.id) => {
            p.active.set(None);
            events::fire(obj(t)?, "blur", false, false, c)?;
        }
        _ => {}
    }
    void()
}
fn attribute(k: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    let n = p.node(id(t)?);
    if k == "getAttributeNames" {
        return Ok(array(n.attrs().iter().map(|a| js(&*a.name.local)), c));
    }
    required(a, 1)?;
    let key = attr_key(n, &arg(a, 0, c)?);
    match k {
        "hasAttribute" => return Ok(n.has_attr(&key).into()),
        "getAttribute" => return Ok(n.attr(&key).map(js).unwrap_or_else(JsValue::null)),
        "setAttribute" => {
            required(a, 2)?;
            attr(n, &key, Some(&arg(a, 1, c)?), c)?
        }
        "toggleAttribute" => {
            let has = n.has_attr(&key);
            let add = a.get(1).map_or(!has, JsValue::to_boolean);
            if has != add {
                attr(n, &key, add.then_some(""), c)?
            }
            return Ok(add.into());
        }
        _ => attr(n, &key, None, c)?,
    }
    void()
}
// A page may declare sources. Playback is owned by the host and requires
// a user action in browser chrome. A script cannot start background audio.
fn media_op(k: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    let n = p.node(id(t)?);
    if !n.has_name("audio") && !n.has_name("video") {
        return Err(typ("Expected media element"));
    }
    match k {
        "canPlayType" => {
            required(a, 1)?;
            let mime = arg(a, 0, c)?.to_ascii_lowercase();
            let mut parts = mime.split(';');
            let kind = parts.next().unwrap_or("").trim();
            let supported = matches!(
                kind,
                "audio/mp4"
                    | "video/mp4"
                    | "audio/mpeg"
                    | "audio/wav"
                    | "audio/x-wav"
                    | "audio/flac"
                    | "audio/ogg"
                    | "audio/aac"
            );
            if !supported {
                return Ok(js(""));
            }
            let mut found = false;
            for param in parts {
                let Some((key, value)) = param.split_once('=') else {
                    continue;
                };
                if key.trim() != "codecs" {
                    continue;
                }
                for codec in value.trim().trim_matches('"').split(',').map(str::trim) {
                    let good = match kind {
                        "video/mp4" => {
                            codec.starts_with("avc1.") || codec == "avc1" || codec == "mp4a.40.2"
                        }
                        "audio/mp4" | "audio/aac" => codec == "mp4a.40.2",
                        "audio/ogg" => codec == "vorbis",
                        "audio/mpeg" => codec == "mp3",
                        "audio/flac" => codec == "flac",
                        "audio/wav" | "audio/x-wav" => codec == "1",
                        _ => false,
                    };
                    if !good {
                        return Ok(js(""));
                    }
                    found = true;
                }
            }
            Ok(js(if found && kind != "video/mp4" {
                "probably"
            } else {
                "maybe"
            }))
        }
        "play" => {
            let denied = err("NotAllowedError", "Use Play in Waypoint's media bar", c);
            Ok(JsPromise::reject(denied, c)?.into())
        }
        "pause" => void(),
        _ => Err(typ("Unknown media operation")),
    }
}
pub(crate) fn install(c: &mut Context) -> JsResult<()> {
    let node = class("Node", Some("EventTarget"), None, c)?;
    let doc = class("Document", Some("Node"), None, c)?;
    let el = class("Element", Some("Node"), None, c)?;
    let html = class("HTMLElement", Some("Element"), None, c)?;
    methods(&el, &[("insertAdjacentHTML", 2)], tree_op, c)?;
    let svg = class("SVGElement", Some("Element"), None, c)?;
    access(&svg, &["style", "dataset"], get, None, c)?;
    forms::install(c)?;
    let media = class("HTMLMediaElement", Some("HTMLElement"), None, c)?;
    let video = class("HTMLVideoElement", Some("HTMLMediaElement"), None, c)?;
    class("HTMLAudioElement", Some("HTMLMediaElement"), None, c)?;
    let source = class("HTMLSourceElement", Some("HTMLElement"), None, c)?;
    access(&source, &["type", "media"], get, Some(set), c)?;
    access(
        &media,
        &["preload", "controls", "autoplay", "loop", "defaultMuted"],
        get,
        Some(set),
        c,
    )?;
    access(&video, &["playsInline", "poster"], get, Some(set), c)?;
    methods(
        &media,
        &[("canPlayType", 1), ("play", 0), ("pause", 0)],
        media_op,
        c,
    )?;
    let frag = class("DocumentFragment", Some("Node"), None, c)?;
    for name in ["Text", "Comment"] {
        let proto = class(name, Some("Node"), None, c)?;
        access(&proto, &["data"], get, Some(set), c)?;
    }
    let sr = shadow::install(c)?;
    shadow::text_slot(c)?;
    methods(&frag, &[("getElementById", 1)], query, c)?;
    access(&sr, &["innerHTML"], get, Some(set), c)?;
    access(&el, &["slot"], get, Some(set), c)?;
    for (key, value) in [
        ("ELEMENT_NODE", 1),
        ("TEXT_NODE", 3),
        ("COMMENT_NODE", 8),
        ("DOCUMENT_NODE", 9),
        ("DOCUMENT_FRAGMENT_NODE", 11),
    ] {
        define(&node, key, value, false, c)?;
        define(
            &obj(&node.get(js_string!("constructor"), c)?)?,
            key,
            value,
            false,
            c,
        )?;
    }
    methods(
        &node,
        &[
            ("appendChild", 1),
            ("insertBefore", 2),
            ("removeChild", 1),
            ("replaceChild", 2),
            ("cloneNode", 0),
            ("normalize", 0),
            ("contains", 1),
            ("getRootNode", 0),
            ("hasChildNodes", 0),
            ("remove", 0),
        ],
        tree_op,
        c,
    )?;
    access(
        &node,
        &[
            "nodeName",
            "nodeType",
            "ownerDocument",
            "baseURI",
            "isConnected",
            "parentNode",
            "parentElement",
            "firstChild",
            "lastChild",
            "childNodes",
            "previousSibling",
            "nextSibling",
        ],
        get,
        None,
        c,
    )?;
    access(&node, &["textContent", "nodeValue"], get, Some(set), c)?;
    for o in [&el, &doc, &frag] {
        methods(
            o,
            &[
                ("querySelector", 1),
                ("querySelectorAll", 1),
                ("getElementsByTagName", 1),
                ("getElementsByClassName", 1),
            ],
            query,
            c,
        )?;
        access(
            o,
            &[
                "children",
                "childElementCount",
                "firstElementChild",
                "lastElementChild",
            ],
            get,
            None,
            c,
        )?;
    }
    for o in [&el, &frag] {
        methods(
            o,
            &[("append", 0), ("prepend", 0), ("replaceChildren", 0)],
            tree_op,
            c,
        )?
    }
    methods(&el, &[("matches", 1), ("closest", 1)], query, c)?;
    methods(
        &el,
        &[
            ("setAttribute", 2),
            ("getAttribute", 1),
            ("removeAttribute", 1),
            ("hasAttribute", 1),
            ("getAttributeNames", 0),
            ("toggleAttribute", 1),
        ],
        attribute,
        c,
    )?;
    access(
        &el,
        &[
            "tagName",
            "localName",
            "namespaceURI",
            "prefix",
            "classList",
            "previousElementSibling",
            "nextElementSibling",
        ],
        get,
        None,
        c,
    )?;
    access(
        &el,
        &["id", "className", "innerHTML", "outerHTML"],
        get,
        Some(set),
        c,
    )?;
    access(&html, &["style", "dataset"], get, None, c)?;
    access(
        &html,
        &[
            "title",
            "innerText",
            "name",
            "disabled",
            "hidden",
            "required",
            "multiple",
            "readOnly",
            "noValidate",
            "formNoValidate",
            "src",
            "href",
            "alt",
            "htmlFor",
        ],
        get,
        Some(set),
        c,
    )?;
    methods(
        &html,
        &[("click", 0), ("focus", 0), ("blur", 0)],
        tree_op,
        c,
    )?;
    methods(
        &doc,
        &[
            ("getElementById", 1),
            ("createElement", 1),
            ("createElementNS", 2),
            ("createTextNode", 1),
            ("createComment", 1),
            ("createDocumentFragment", 0),
        ],
        query,
        c,
    )?;
    access(
        &doc,
        &[
            "readyState",
            "URL",
            "documentURI",
            "defaultView",
            "activeElement",
            "documentElement",
            "body",
            "head",
            "currentScript",
            "characterSet",
            "visibilityState",
            "hidden",
        ],
        doc_get,
        None,
        c,
    )?;
    access(
        &doc,
        &["title", "cookie", "location"],
        doc_get,
        Some(set),
        c,
    )?;
    define(
        &c.global_object(),
        "document",
        wrap(page(c).root(), c),
        false,
        c,
    )
}
