use super::*;
use boa_engine::job::PromiseJob;
pub(crate) enum Change {
    Attr(String, Option<String>),
    Text(String),
    Children(Vec<NodeId>, Vec<NodeId>, Option<NodeId>, Option<NodeId>),
}
#[derive(Debug, Trace, Finalize, JsData)]
struct Observer(JsObject);
struct Rule {
    id: NodeId,
    subtree: bool,
    attributes: bool,
    child_list: bool,
    text: bool,
    old_attribute: bool,
    old_text: bool,
    filter: Option<Vec<String>>,
    detached: Vec<NodeId>,
}
pub(crate) struct Subscription {
    observer: JsObject,
    rules: Vec<Rule>,
    records: Vec<JsValue>,
}
fn construct(_: &str, _: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let callback = a
        .get_or_undefined(0)
        .as_callable()
        .ok_or_else(|| typ("Expected observer callback"))?;
    Ok(instance("MutationObserver", Observer(callback), c).into())
}
fn observe(name: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let me = obj(t)?;
    if !me.is::<Observer>() {
        return Err(typ("Invalid observer"));
    }
    let p = page(c);
    if name == "disconnect" {
        p.observers.borrow_mut().retain(|s| s.observer != me);
        return void();
    }
    if name == "takeRecords" {
        let records = p
            .observers
            .borrow_mut()
            .iter_mut()
            .find(|s| s.observer == me)
            .map(|s| std::mem::take(&mut s.records))
            .unwrap_or_default();
        return Ok(array(records, c));
    }
    required(a, 2)?;
    let id = dom::id(&a[0])?;
    let opts = &a[1];
    let old_attribute = bool_opt(opts, "attributeOldValue", c)?;
    let old_text = bool_opt(opts, "characterDataOldValue", c)?;
    let f = value_opt(opts, "attributeFilter", c)?;
    let filter = if f.is_undefined() {
        None
    } else {
        let a = JsArray::from_object(obj(&f)?)?;
        let mut names = vec![];
        let len = a.length(c)?;
        if len > 4096 {
            return Err(range("Filter limit"));
        }
        for i in 0..len {
            names.push(text(&a.get(i, c)?, c)?)
        }
        Some(names)
    };
    let att = value_opt(opts, "attributes", c)?;
    let data = value_opt(opts, "characterData", c)?;
    let attributes = if att.is_undefined() {
        old_attribute || filter.is_some()
    } else {
        att.to_boolean()
    };
    let text = if data.is_undefined() {
        old_text
    } else {
        data.to_boolean()
    };
    let child_list = bool_opt(opts, "childList", c)?;
    let subtree = bool_opt(opts, "subtree", c)?;
    if !(attributes || child_list || text)
        || (!attributes && (filter.is_some() || old_attribute))
        || (!text && old_text)
    {
        return Err(typ("Invalid mutation observer options"));
    }
    let rule = Rule {
        detached: vec![],
        id,
        subtree,
        attributes,
        child_list,
        text,
        old_attribute,
        old_text,
        filter,
    };
    let mut subs = p.observers.borrow_mut();
    if let Some(sub) = subs.iter_mut().find(|s| s.observer == me) {
        sub.rules.retain(|r| r.id != id);
        sub.rules.push(rule);
    } else {
        if subs.len() >= 512 {
            return Err(range("Observer limit"));
        }
        subs.push(Subscription {
            observer: me,
            rules: vec![rule],
            records: Vec::new(),
        });
    }
    void()
}
fn flush(c: &mut Context) -> Ret {
    let p = page(c);
    p.observer_queued.set(false);
    let slots = p.shadow.pending.take();
    let todo: Vec<_> = p
        .observers
        .borrow()
        .iter()
        .filter(|s| !s.records.is_empty())
        .map(|s| s.observer.clone())
        .collect();
    // Detached descendants remain observable until this checkpoint.
    for sub in p.observers.borrow_mut().iter_mut() {
        for r in &mut sub.rules {
            r.detached.clear()
        }
    }
    for me in todo {
        let records = p
            .observers
            .borrow_mut()
            .iter_mut()
            .find(|s| s.observer == me)
            .map(|s| std::mem::take(&mut s.records))
            .unwrap_or_default();
        if records.is_empty() {
            continue;
        }
        let f = me.downcast_ref::<Observer>().expect("Observer").0.clone();
        let receiver = me.into();
        if let Err(e) = f.call(&receiver, &[array(records, c), receiver.clone()], c) {
            p.record(e)
        }
    }
    for slot in slots {
        events::fire(dom::wrap(slot, c), "slotchange", true, false, c)?;
    }
    void()
}
pub(crate) fn change(target: NodeId, kind: Change, c: &mut Context) -> JsResult<()> {
    let p = page(c);
    p.revision.set(p.revision.get().wrapping_add(1));
    let mut dirty = match &kind {
        Change::Children(..) => shadow::update(&p, target),
        Change::Attr(k, _) if k == "slot" || k == "name" => shadow::update(&p, target),
        _ => false,
    };
    for sub in p.observers.borrow_mut().iter_mut() {
        let (mut hit, mut old) = (false, false);
        for rule in &mut sub.rules {
            if target != rule.id
                && !(rule.subtree
                    && (rule.detached.contains(&target)
                        || p.node(target)
                            .ancestors_it(None)
                            .any(|n| n.id == rule.id || rule.detached.contains(&n.id))))
            {
                continue;
            }
            if rule.subtree
                && let Change::Children(_, removed, _, _) = &kind
                && !removed.is_empty()
            {
                rule.detached.extend(removed);
                dirty = true;
            }
            match &kind {
                Change::Attr(name, _)
                    if rule.attributes && rule.filter.as_ref().is_none_or(|f| f.contains(name)) =>
                {
                    hit = true;
                    old |= rule.old_attribute
                }
                Change::Text(_) if rule.text => {
                    hit = true;
                    old |= rule.old_text
                }
                Change::Children(a, r, _, _)
                    if rule.child_list && !(a.is_empty() && r.is_empty()) =>
                {
                    hit = true
                }
                _ => {}
            }
        }
        if !hit {
            continue;
        }
        if sub.records.len() >= 4096 {
            return Err(range("Mutation record limit"));
        }
        let rec = JsObject::with_object_proto(c.intrinsics());
        let mut add = vec![];
        let mut rem = vec![];
        let mut name = JsValue::null();
        let mut old_value = JsValue::null();
        let (mut prev, mut next) = (None, None);
        let label = match &kind {
            Change::Attr(key, value) => {
                name = js(key);
                if old && let Some(v) = value {
                    old_value = js(v)
                }
                "attributes"
            }
            Change::Text(v) => {
                if old {
                    old_value = js(v)
                }
                "characterData"
            }
            Change::Children(a, r, l, h) => {
                prev = *l;
                next = *h;
                add.clone_from(a);
                rem.clone_from(r);
                "childList"
            }
        };
        field(&rec, "type", js(label), c)?;
        field(&rec, "target", dom::wrap(target, c), c)?;
        field(&rec, "attributeName", name, c)?;
        field(&rec, "oldValue", old_value, c)?;
        field(&rec, "addedNodes", collections::list(add, c)?, c)?;
        field(&rec, "removedNodes", collections::list(rem, c)?, c)?;
        field(&rec, "attributeNamespace", JsValue::null(), c)?;
        for (key, id) in [("previousSibling", prev), ("nextSibling", next)] {
            field(
                &rec,
                key,
                id.map(|i| JsValue::from(dom::wrap(i, c)))
                    .unwrap_or_else(JsValue::null),
                c,
            )?;
        }
        sub.records.push(rec.into());
        dirty = true;
    }
    if dirty && !p.observer_queued.replace(true) {
        c.enqueue_job(PromiseJob::new(flush).into());
    }
    Ok(())
}
pub(crate) fn install(c: &mut Context) -> JsResult<()> {
    let proto = class("MutationObserver", None, Some((1, construct)), c)?;
    methods(
        &proto,
        &[("observe", 2), ("disconnect", 0), ("takeRecords", 0)],
        observe,
        c,
    )
}
