//! Current control values live separately from the HTML defaults.
use super::*;
#[derive(Default, Clone)]
pub(crate) struct State {
    value: Option<String>,
    checked: Option<bool>,
    selected: Option<bool>,
    indeterminate: bool,
    custom: String,
    submitting: bool,
    resetting: bool,
}
fn state(p: &Page, n: NodeRef<'_>) -> State {
    p.controls.borrow().get(&n.id).cloned().unwrap_or_default()
}
fn kind(n: NodeRef<'_>) -> String {
    let name = n.attr("type").unwrap_or_default().to_ascii_lowercase();
    if n.has_name("button") {
        return match name.as_str() {
            "button" | "reset" => name,
            _ => "submit".into(),
        };
    }
    if n.has_name("select") {
        return if n.has_attr("multiple") {
            "select-multiple"
        } else {
            "select-one"
        }
        .into();
    }
    if n.has_name("textarea") {
        return "textarea".into();
    }
    if n.has_name("input")
        && !matches!(
            name.as_str(),
            "color"
                | "hidden"
                | "date"
                | "time"
                | "datetime-local"
                | "month"
                | "week"
                | "number"
                | "range"
                | "file"
                | "password"
                | "email"
                | "search"
                | "tel"
                | "url"
                | "checkbox"
                | "radio"
                | "button"
                | "submit"
                | "reset"
                | "image"
        )
    {
        return "text".into();
    }
    name
}
const INTERFACES: &[(&str, &str)] = &[
    ("input", "HTMLInputElement"),
    ("button", "HTMLButtonElement"),
    ("form", "HTMLFormElement"),
    ("textarea", "HTMLTextAreaElement"),
    ("select", "HTMLSelectElement"),
    ("option", "HTMLOptionElement"),
    ("fieldset", "HTMLFieldSetElement"),
    ("label", "HTMLLabelElement"),
];
pub(crate) fn interface(n: NodeRef<'_>) -> &'static str {
    INTERFACES
        .iter()
        .find(|(tag, _)| n.has_name(tag))
        .map_or("HTMLElement", |(_, name)| *name)
}
fn form(n: NodeRef<'_>) -> Option<NodeRef<'_>> {
    if let Some(id) = n.attr("form") {
        let root = n.ancestors_it(None).last()?;
        if !root.is_document() || id.is_empty() {
            return None;
        }
        return root
            .descendants_it()
            .find(|x| x.attr("id").is_some_and(|v| v == id))
            .filter(|x| x.has_name("form"));
    }
    n.ancestors_it(None).find(|x| x.has_name("form"))
}
pub(crate) fn controls(owner: NodeRef<'_>) -> Vec<NodeRef<'_>> {
    let root = owner.ancestors_it(None).last().unwrap_or(owner);
    let id = owner
        .attr("id")
        .filter(|v| !v.is_empty() && root.is_document());
    let external = id.as_ref().is_some_and(|v| {
        root.descendants_it()
            .find(|x| x.attr("id").as_ref() == Some(v))
            .is_some_and(|x| x.id == owner.id)
    });
    let start = if external { root } else { owner };
    start
        .descendants_it()
        .filter(|n| {
            if ![
                "input", "button", "select", "textarea", "fieldset", "output",
            ]
            .iter()
            .any(|k| n.has_name(k))
            {
                return false;
            }
            if let Some(link) = n.attr("form") {
                external && Some(link) == id
            } else {
                form(*n).is_some_and(|f| f.id == owner.id)
            }
        })
        .collect()
}
pub(crate) fn disabled(n: NodeRef<'_>) -> bool {
    if n.has_attr("disabled") {
        return true;
    }
    if n.has_name("option") {
        return n
            .parent()
            .is_some_and(|x| x.has_name("optgroup") && x.has_attr("disabled"));
    }
    if !["button", "input", "select", "textarea", "fieldset"]
        .iter()
        .any(|k| n.has_name(k))
    {
        return false;
    }
    n.ancestors_it(None).any(|parent| {
        parent.has_name("fieldset")
            && parent.has_attr("disabled")
            && !parent
                .children_it(false)
                .find(|x| x.has_name("legend"))
                .is_some_and(|legend| n.ancestors_it(None).any(|x| x.id == legend.id))
    })
}
fn options(n: NodeRef<'_>) -> Vec<NodeRef<'_>> {
    n.descendants_it()
        .filter(|x| x.has_name("option"))
        .collect()
}
fn option_value(n: NodeRef<'_>) -> String {
    n.attr("value").map(|x| x.to_string()).unwrap_or_else(|| {
        n.text()
            .split_ascii_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    })
}
fn selected(p: &Page, n: NodeRef<'_>) -> Option<usize> {
    let opts = options(n);
    let is_selected = |x: &NodeRef<'_>| {
        state(p, *x)
            .selected
            .unwrap_or_else(|| x.has_attr("selected"))
    };
    if n.has_attr("multiple") {
        return opts.iter().position(is_selected);
    }
    opts.iter().rposition(is_selected).or_else(|| {
        if opts.iter().any(|x| state(p, *x).selected.is_some())
            || n.attr("size")
                .is_some_and(|s| s.parse::<usize>().unwrap_or(0) > 1)
        {
            None
        } else {
            opts.iter().position(|x| !x.has_attr("disabled"))
        }
    })
}
fn choose(p: &Page, n: NodeRef<'_>, i: Option<usize>) {
    for (j, option) in options(n).iter().enumerate() {
        p.controls
            .borrow_mut()
            .entry(option.id)
            .or_default()
            .selected = Some(Some(j) == i)
    }
}
fn checked(p: &Page, n: NodeRef<'_>) -> bool {
    state(p, n).checked.unwrap_or_else(|| n.has_attr("checked"))
}
fn group(n: NodeRef<'_>) -> Vec<NodeRef<'_>> {
    let name = n.attr("name").unwrap_or_default();
    if name.is_empty() || kind(n) != "radio" {
        return vec![n];
    }
    let owner = form(n).map(|v| v.id);
    let root = n.ancestors_it(None).last().unwrap_or(n);
    std::iter::once(root)
        .chain(root.descendants_it())
        .filter(|x| {
            x.has_name("input")
                && kind(*x) == "radio"
                && x.attr("name").is_some_and(|val| val == name)
                && form(*x).map(|v| v.id) == owner
        })
        .collect()
}
fn set_checked(p: &Page, n: NodeRef<'_>, v: bool) {
    if v && kind(n) == "radio" {
        for x in group(n) {
            p.controls.borrow_mut().entry(x.id).or_default().checked = Some(x.id == n.id)
        }
    } else {
        p.controls.borrow_mut().entry(n.id).or_default().checked = Some(v)
    }
}
fn value(p: &Page, n: NodeRef<'_>) -> String {
    if n.has_name("option") {
        return option_value(n);
    }
    if n.has_name("select") {
        return selected(p, n)
            .and_then(|i| options(n).get(i).copied())
            .map(option_value)
            .unwrap_or_default();
    }
    if let Some(v) = state(p, n).value {
        return v;
    }
    if n.has_name("textarea") {
        return n.text().to_string();
    }
    n.attr("value").map(|v| v.to_string()).unwrap_or_else(|| {
        if n.has_name("input") && matches!(kind(n).as_str(), "checkbox" | "radio") {
            "on".into()
        } else {
            String::new()
        }
    })
}
fn missing(p: &Page, n: NodeRef<'_>) -> bool {
    if disabled(n) || n.has_attr("readonly") {
        return false;
    }
    if kind(n) == "radio" {
        let set = group(n);
        return set.iter().any(|x| x.has_attr("required")) && !set.iter().any(|x| checked(p, *x));
    }
    if !n.has_attr("required") {
        return false;
    }
    match kind(n).as_str() {
        "checkbox" => !checked(p, n),
        "hidden" | "button" | "submit" | "reset" => false,
        _ => value(p, n).is_empty(),
    }
}
fn valid(p: &Page, n: NodeRef<'_>) -> bool {
    if disabled(n) || n.has_attr("readonly") {
        return true;
    }
    if n.has_name("fieldset")
        || n.has_name("output")
        || matches!(kind(n).as_str(), "hidden" | "button" | "reset")
    {
        return true;
    }
    !missing(p, n) && state(p, n).custom.is_empty()
}
fn get(k: &str, t: &JsValue, _: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    let n = p.node(dom::id(t)?);
    let st = state(&p, n);
    Ok(match k {
        "elements" => return collections::live(n.id, "formElements", String::new(), c),
        "length" if n.has_name("form") => controls(n).len().into(),
        "length" => options(n).len().into(),
        "type" => js(kind(n)),
        "checked" => checked(&p, n).into(),
        "defaultChecked" => n.has_attr("checked").into(),
        "indeterminate" => st.indeterminate.into(),
        "defaultSelected" => n.has_attr("selected").into(),
        "selected" => {
            let mut yes = st.selected.unwrap_or_else(|| n.has_attr("selected"));
            if let Some(s) = n.ancestors_it(None).find(|x| x.has_name("select"))
                && !s.has_attr("multiple")
            {
                yes = selected(&p, s).is_some_and(|i| options(s)[i].id == n.id)
            }
            yes.into()
        }
        "selectedIndex" => selected(&p, n).map_or(-1, |i| i as i32).into(),
        "options" => return collections::live(n.id, "getElementsByTagName", "option".into(), c),
        "form" => form(n)
            .map(|f| JsValue::from(dom::wrap(f.id, c)))
            .unwrap_or_else(JsValue::null),
        "defaultValue" if n.has_name("textarea") => js(n.text()),
        "defaultValue" => js(n.attr("value").unwrap_or_default()),
        "validity" => {
            let v = JsObject::with_object_proto(c.intrinsics());
            field(&v, "valid", valid(&p, n), c)?;
            field(&v, "customError", !st.custom.is_empty(), c)?;
            field(&v, "valueMissing", missing(&p, n), c)?;
            v.into()
        }
        _ => js(value(&p, n)),
    })
}
fn set(k: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    let n = p.node(dom::id(t)?);
    let v = a.get_or_undefined(0);
    let flag = v.to_boolean();
    match k {
        "checked" => set_checked(&p, n, flag),
        "defaultChecked" => dom::attr(n, "checked", flag.then_some(""), c)?,
        "defaultSelected" => dom::attr(n, "selected", flag.then_some(""), c)?,
        "indeterminate" => {
            p.controls
                .borrow_mut()
                .entry(n.id)
                .or_default()
                .indeterminate = flag
        }
        "selected" => {
            if flag
                && let Some(s) = n.ancestors_it(None).find(|x| x.has_name("select"))
                && !s.has_attr("multiple")
            {
                choose(&p, s, options(s).iter().position(|o| o.id == n.id))
            } else {
                p.controls.borrow_mut().entry(n.id).or_default().selected = Some(flag)
            }
        }
        "selectedIndex" => choose(&p, n, usize::try_from(v.to_i32(c)?).ok()),
        "type" => dom::attr(n, k, Some(&text(v, c)?), c)?,
        "defaultValue" if n.has_name("textarea") => {
            obj(t)?.set(js_string!("textContent"), v.clone(), true, c)?;
        }
        _ => {
            let s = if k == "value" && v.is_null() {
                String::new()
            } else {
                text(v, c)?
            };
            if k == "value" && n.has_name("select") {
                choose(&p, n, options(n).iter().position(|o| option_value(*o) == s))
            } else if k == "value"
                && (n.has_name("textarea")
                    || n.has_name("input")
                        && !matches!(
                            kind(n).as_str(),
                            "checkbox" | "radio" | "button" | "submit" | "reset" | "hidden"
                        ))
            {
                p.controls.borrow_mut().entry(n.id).or_default().value = Some(s)
            } else {
                dom::attr(n, "value", Some(&s), c)?
            }
        }
    }
    void()
}
fn validate(n: NodeRef<'_>, c: &mut Context) -> JsResult<bool> {
    let p = page(c);
    let candidates = if n.has_name("form") {
        controls(n)
    } else {
        vec![n]
    };
    let invalid = candidates
        .into_iter()
        .filter(|x| !valid(&p, *x))
        .map(|x| x.id)
        .collect::<Vec<_>>();
    for id in &invalid {
        events::fire(dom::wrap(*id, c), "invalid", false, true, c)?;
    }
    Ok(invalid.is_empty())
}
fn reset(n: NodeRef<'_>, c: &mut Context) -> JsResult<()> {
    let p = page(c);
    if state(&p, n).resetting {
        return Ok(());
    }
    p.controls.borrow_mut().entry(n.id).or_default().resetting = true;
    let allow = events::fire(dom::wrap(n.id, c), "reset", true, true, c);
    p.controls.borrow_mut().entry(n.id).or_default().resetting = false;
    if allow? {
        for x in controls(n) {
            let mut state = p.controls.borrow_mut();
            if let Some(st) = state.get_mut(&x.id) {
                st.value = None;
                st.checked = None;
                st.selected = None;
            }
            if x.has_name("select") {
                for o in options(x) {
                    if let Some(st) = state.get_mut(&o.id) {
                        st.selected = None
                    }
                }
            }
        }
    }
    Ok(())
}
fn submitter(owner: NodeRef<'_>, v: &JsValue, c: &mut Context) -> JsResult<Option<NodeId>> {
    if v.is_null_or_undefined() {
        return Ok(None);
    }
    let p = page(c);
    let node = p.node(dom::id(v)?);
    if !(node.has_name("button") || node.has_name("input"))
        || !matches!(kind(node).as_str(), "submit" | "image")
    {
        return Err(typ("Expected a submit button"));
    }
    if form(node).is_none_or(|x| x.id != owner.id) {
        return Err(err("NotFoundError", "Submitter belongs to another form", c));
    }
    Ok(Some(node.id))
}
// The host owns navigation. This dispatches validation and cancellable submission only.
fn request_submit(owner: NodeRef<'_>, button: Option<NodeId>, c: &mut Context) -> JsResult<()> {
    let p = page(c);
    if state(&p, owner).submitting {
        return Ok(());
    }
    p.controls
        .borrow_mut()
        .entry(owner.id)
        .or_default()
        .submitting = true;
    let result = (|| -> JsResult<()> {
        if owner.has_attr("novalidate")
            || button.is_some_and(|id| p.node(id).has_attr("formnovalidate"))
            || validate(owner, c)?
        {
            events::submit(dom::wrap(owner.id, c), button, c)?;
        }
        Ok(())
    })();
    p.controls
        .borrow_mut()
        .entry(owner.id)
        .or_default()
        .submitting = false;
    result
}
pub(crate) fn entries(a: &[JsValue], c: &mut Context) -> JsResult<Vec<(String, String)>> {
    let p = page(c);
    let mut out = Vec::new();
    if a.get_or_undefined(0).is_undefined() {
        return Ok(out);
    }
    let owner = p.node(dom::id(&a[0])?);
    if !owner.has_name("form") {
        return Err(typ("Expected a form"));
    }
    let submit = submitter(owner, a.get_or_undefined(1), c)?;
    for n in controls(owner) {
        if disabled(n)
            || n.has_name("output")
            || n.has_name("fieldset")
            || n.ancestors_it(None).any(|x| x.has_name("datalist"))
        {
            continue;
        }
        let Some(name) = n.attr("name").filter(|s| !s.is_empty()) else {
            continue;
        };
        match kind(n).as_str() {
            "submit" | "reset" | "button" | "image" if Some(n.id) != submit => continue,
            "checkbox" | "radio" if !checked(&p, n) => continue,
            "file" => return Err(err("NotSupportedError", "File fields are unavailable", c)),
            "select-one" | "select-multiple" => {
                let single = (!n.has_attr("multiple")).then(|| selected(&p, n));
                for (i, o) in options(n).into_iter().enumerate() {
                    let picked = single.map_or_else(
                        || {
                            state(&p, o)
                                .selected
                                .unwrap_or_else(|| o.has_attr("selected"))
                        },
                        |x| x == Some(i),
                    );
                    if picked && !disabled(o) {
                        out.push((name.to_string(), option_value(o)))
                    }
                }
            }
            _ => out.push((name.to_string(), value(&p, n))),
        }
    }
    Ok(out)
}
fn op(k: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    let n = p.node(dom::id(t)?);
    match k {
        "setCustomValidity" => {
            required(a, 1)?;
            let msg = arg(a, 0, c)?;
            p.controls.borrow_mut().entry(n.id).or_default().custom = msg;
        }
        "reset" => reset(n, c)?,
        "requestSubmit" => {
            let button = submitter(n, a.get_or_undefined(0), c)?;
            request_submit(n, button, c)?;
        }
        _ => return Ok(validate(n, c)?.into()),
    }
    void()
}
// The tentative checked state is visible during click handlers. Cancellation
// restores the previous choice without producing input/change events.
pub(crate) fn activate(id: NodeId, c: &mut Context) -> JsResult<()> {
    let p = page(c);
    let n = p.node(id);
    let k = kind(n);
    let target = dom::wrap(id, c);
    let toggles = n.has_name("input") && matches!(k.as_str(), "checkbox" | "radio");
    let mut saved = vec![];
    let was = checked(&p, n);
    if toggles {
        for x in group(n) {
            let st = state(&p, x);
            saved.push((x.id, st.checked, st.indeterminate))
        }
        set_checked(&p, n, k == "radio" || !was);
        p.controls.borrow_mut().entry(id).or_default().indeterminate = false;
    }
    let result = events::fire(target.clone(), "click", true, true, c);
    if !matches!(result, Ok(true)) {
        for (i, old, indeterminate) in saved {
            let mut controls = p.controls.borrow_mut();
            let st = controls.entry(i).or_default();
            st.checked = old;
            st.indeterminate = indeterminate
        }
    } else if toggles && (k != "radio" || !was) && n.ancestors_it(None).any(|x| x.is_document()) {
        events::fire(target.clone(), "input", true, false, c)?;
        events::fire(target, "change", true, false, c)?;
    } else if (n.has_name("button") || n.has_name("input"))
        && let Some(f) = form(n)
    {
        match k.as_str() {
            "reset" => reset(f, c)?,
            "submit" | "image" => request_submit(f, Some(n.id), c)?,
            _ => {}
        }
    }
    result.map(|_| ())
}
pub(crate) fn install(c: &mut Context) -> JsResult<()> {
    for &(tag, name) in INTERFACES {
        let proto = class(name, Some("HTMLElement"), None, c)?;
        if tag == "form" {
            access(&proto, &["elements", "length"], get, None, c)?;
            methods(&proto, &[("reset", 0), ("requestSubmit", 0)], op, c)?;
        } else {
            access(&proto, &["form"], get, None, c)?;
        }
        if !matches!(tag, "option" | "label") {
            methods(
                &proto,
                &[("checkValidity", 0), ("reportValidity", 0)],
                op,
                c,
            )?;
            if tag != "form" {
                access(&proto, &["validity"], get, None, c)?;
                methods(&proto, &[("setCustomValidity", 1)], op, c)?;
            }
        }
        let writable: &[&str] = match tag {
            "input" => &[
                "type",
                "value",
                "defaultValue",
                "checked",
                "defaultChecked",
                "indeterminate",
            ],
            "textarea" => &["value", "defaultValue"],
            "select" => &["value", "selectedIndex"],
            "option" => &["value", "selected", "defaultSelected"],
            "button" => &["type", "value"],
            _ => &[],
        };
        access(&proto, writable, get, Some(set), c)?;
        if matches!(tag, "select" | "textarea" | "fieldset") {
            access(&proto, &["type"], get, None, c)?
        }
        if tag == "select" {
            access(&proto, &["options", "length"], get, None, c)?;
        }
    }
    Ok(())
}
