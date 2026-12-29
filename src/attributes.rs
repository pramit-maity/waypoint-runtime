use super::*;
#[derive(Debug, Trace, Finalize, JsData, Clone, Copy)]
#[boa_gc(unsafe_empty_trace)]
struct Access {
    node: NodeId,
    kind: &'static str,
}
fn source(a: &[JsValue]) -> JsResult<(JsObject, NodeId, &'static str)> {
    let o = obj(&a[0])?;
    let data = o
        .downcast_ref::<Access>()
        .ok_or_else(|| typ("Invalid attribute object"))?;
    Ok((o.clone(), data.node, data.kind))
}
fn hyphen(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if ch.is_ascii_uppercase() {
            out.push('-');
            out.push(ch.to_ascii_lowercase())
        } else {
            out.push(ch)
        }
    }
    out
}
fn camel(s: &str) -> String {
    let mut chars = s.chars().peekable();
    let mut out = String::new();
    while let Some(ch) = chars.next() {
        if ch == '-' && chars.peek().is_some_and(char::is_ascii_lowercase) {
            out.push(chars.next().unwrap().to_ascii_uppercase())
        } else {
            out.push(ch)
        }
    }
    out
}
fn tokens(n: NodeRef<'_>) -> Vec<String> {
    let mut out = Vec::new();
    for k in n.attr("class").unwrap_or_default().split_ascii_whitespace() {
        if !out.iter().any(|v| v == k) {
            out.push(k.to_owned())
        }
    }
    out
}
fn styles(n: NodeRef<'_>) -> Vec<(String, String)> {
    declarations(&n.attr("style").unwrap_or_default())
}
fn declarations(raw: &str) -> Vec<(String, String)> {
    let mut result = vec![];
    let mut start = 0;
    let mut depth = 0;
    let mut quote = None;
    let mut escaped = false;
    for (i, ch) in raw.char_indices().chain(std::iter::once((raw.len(), ';'))) {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            if ch == q {
                quote = None
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '(' => depth += 1,
            ')' => depth = (depth - 1).max(0),
            ';' if depth == 0 => {
                if let Some((k, s)) = raw[start..i].split_once(':') {
                    let k = k.trim();
                    result.push((
                        if k.starts_with("--") {
                            k.into()
                        } else {
                            k.to_ascii_lowercase()
                        },
                        s.trim().to_owned(),
                    ))
                }
                start = i + 1
            }
            _ => {}
        }
    }
    result
}
fn split_priority(v: &str) -> (&str, bool) {
    if let Some((v, k)) = v.rsplit_once('!')
        && k.trim().eq_ignore_ascii_case("important")
    {
        (v.trim_end(), true)
    } else {
        (v.trim(), false)
    }
}
fn valid(k: &str, v: &str) -> bool {
    let (value, _) = split_priority(v);
    if value.is_empty() || k.is_empty() {
        return false;
    }
    if value.contains("var(")
        || matches!(
            value,
            "initial" | "inherit" | "revert" | "unset" | "revert-layer"
        )
    {
        return true;
    }
    if !k.starts_with("--") && (k == "color" || k.ends_with("-color")) {
        return value.eq_ignore_ascii_case("currentcolor")
            || value.parse::<csscolorparser::Color>().is_ok()
            || ["oklch(", "oklab(", "color(", "lab(", "lch(", "color-mix("]
                .iter()
                .any(|s| value.starts_with(s) && value.ends_with(')'));
    }
    if k == "display" {
        return matches!(
            value,
            "none"
                | "inline"
                | "block"
                | "flow-root"
                | "inline-block"
                | "flex"
                | "grid"
                | "inline-grid"
                | "inline-flex"
                | "contents"
                | "list-item"
                | "table"
                | "inline-table"
                | "table-row"
                | "table-cell"
                | "ruby"
                | "table-row-group"
        );
    }
    if matches!(k, "padding" | "margin" | "inset") {
        return (1..=4).contains(&value.split_ascii_whitespace().count()) || value.contains('(');
    }
    true
}
// Resolve shorthand sides in source order. Keep the priority alongside the value.
fn candidate(k: &str, v: &str, prop: &str) -> Option<(String, bool)> {
    if !valid(k, v) {
        return None;
    }
    let (val, important) = split_priority(v);
    if k == prop {
        return Some((val.to_owned(), important));
    }
    if !matches!(
        k,
        "padding" | "margin" | "inset" | "border-color" | "border-width" | "border-style"
    ) {
        return None;
    }
    let mut parts = k.split('-');
    let group = parts.next()?;
    let suffix = parts.next();
    let side = if group == "inset" {
        prop
    } else {
        prop.strip_prefix(group)?.strip_prefix('-')?
    };
    let side = if let Some(suffix) = suffix {
        side.strip_suffix(suffix)?.strip_suffix('-')?
    } else {
        side
    };
    let index = match side {
        "top" => 0,
        "right" => 1,
        "bottom" => 2,
        "left" => 3,
        _ => return None,
    };
    let tokens: Vec<_> = val.split_ascii_whitespace().collect();
    let i = match tokens.len() {
        1 => 0,
        2 => index % 2,
        3 if index == 3 => 1,
        3 | 4 => index,
        _ => return None,
    };
    Some((tokens[i].into(), important))
}
fn resolve(n: NodeRef<'_>, prop: &str, css: bool, p: &Page) -> Option<(String, bool)> {
    let mut best = None;
    let mut apply = |pairs: Vec<(String, String)>, specificity: u32| {
        for (k, v) in pairs {
            if let Some((value, imp)) = candidate(&k, &v, prop) {
                let weight = (imp, specificity);
                if best.as_ref().is_none_or(|(prev, _)| weight >= *prev) {
                    best = Some((weight, value))
                }
            }
        }
    };
    if css {
        for sheet in p
            .node(shadow::root(p, n.id))
            .descendants_it()
            .filter(|x| x.has_name("style"))
        {
            let source = sheet.text();
            for rule in source.split('}') {
                if let Some((sel, body)) = rule.split_once('{')
                    && let Ok(m) = Matcher::new(sel.trim())
                    && let Some(specificity) = m.specificity_for(&n)
                {
                    apply(declarations(body), specificity);
                }
            }
        }
    }
    apply(styles(n), u32::MAX);
    best.map(|((imp, _), v)| (v, imp))
}
fn default_display(n: NodeRef<'_>) -> &'static str {
    if n.has_attr("hidden") {
        return "none";
    }
    match n.node_name().unwrap_or_default().as_ref() {
        "html" | "body" | "main" | "div" | "article" | "aside" | "section" | "p" | "nav"
        | "header" | "footer" | "form" | "figure" | "figcaption" | "h1" | "h2" | "h3" | "h4"
        | "h5" | "h6" | "pre" | "fieldset" | "details" | "ul" | "ol" | "blockquote" | "hr"
        | "address" | "dl" | "dt" | "dd" => "block",
        "style" | "script" | "head" | "link" | "meta" | "template" | "title" | "base" => "none",
        "input" if n.attr("type").is_some_and(|v| v.as_ref() == "hidden") => "none",
        "button" | "input" | "textarea" | "select" => "inline-block",
        "li" => "list-item",
        "table" => "table",
        "tr" => "table-row",
        "tbody" => "table-row-group",
        "td" | "th" => "table-cell",
        _ => "inline",
    }
}
fn computed(n: NodeRef<'_>, prop: &str, p: &Page, depth: usize) -> String {
    if depth >= 24 {
        return String::new();
    }
    let inherited = matches!(
        prop,
        "color"
            | "font-size"
            | "font-style"
            | "font-family"
            | "font-weight"
            | "visibility"
            | "text-align"
            | "line-height"
    ) || prop.starts_with("--");
    let mut node = n;
    let mut v = loop {
        let value = resolve(node, prop, true, p)
            .map(|a| a.0)
            .unwrap_or_default();
        let inherit = value == "inherit" || (inherited && matches!(value.as_str(), "" | "unset"));
        if inherit
            && let Some(parent) = node
                .parent()
                .and_then(|v| shadow::info(p, v.id).map(|s| p.node(s.host)).or(Some(v)))
                .filter(NodeRef::is_element)
        {
            node = parent;
            continue;
        }
        if !matches!(
            value.as_str(),
            "" | "inherit" | "unset" | "initial" | "revert"
        ) {
            break value;
        }
        break match prop {
            "display" => default_display(node),
            "position" => "static",
            "opacity" => "1",
            "visibility" => "visible",
            "color" => "rgb(0, 0, 0)",
            "background-color" => "rgba(0, 0, 0, 0)",
            "font-size" => "16px",
            "font-weight" => "400",
            _ if prop.starts_with("margin-") || prop.starts_with("padding-") => "0px",
            _ => "",
        }
        .into();
    };
    if let Some(var) = v.strip_prefix("var(").and_then(|x| x.strip_suffix(')')) {
        let (k, default) = var.split_once(',').unwrap_or((var, ""));
        let next = computed(node, k.trim(), p, depth + 1);
        v = if next.is_empty() {
            default.trim().into()
        } else {
            next
        }
    }
    if !prop.starts_with("--")
        && (prop == "color" || prop.ends_with("-color"))
        && let Ok(col) = v.parse::<csscolorparser::Color>()
    {
        let [r, g, b, a] = col.to_rgba8();
        return if a == 255 {
            format!("rgb({r}, {g}, {b})")
        } else {
            format!("rgba({r}, {g}, {b}, {})", col.to_array()[3])
        };
    }
    if v == "0" && (prop.starts_with("margin-") || prop.starts_with("padding-")) {
        return "0px".into();
    }
    v
}
fn read_property(n: NodeRef<'_>, key: &str, kind: &str, c: &Context) -> String {
    let p = page(c);
    if kind == "computed" {
        return computed(n, key, &p, 0);
    }
    resolve(n, key, false, &p)
        .map(|(v, imp)| if imp { format!("{v} !important") } else { v })
        .unwrap_or_default()
}
pub(crate) fn install(c: &mut Context) -> JsResult<()> {
    method(
        &c.global_object(),
        "getComputedStyle",
        1,
        |_, a, c| {
            let id = dom::id(a.get_or_undefined(0))?;
            if !page(c).node(id).is_element() {
                return Err(typ("Expected Element"));
            }
            if !a.get_or_undefined(1).is_null_or_undefined() && !arg(a, 1, c)?.is_empty() {
                return Err(typ("Pseudo-element styles are unsupported"));
            }
            facade(id, "computed", c)
        },
        c,
    )
}
fn style_set(n: NodeRef<'_>, key: &str, v: &str, c: &mut Context) -> JsResult<()> {
    if !v.is_empty() && !valid(key, v) {
        return Ok(());
    }
    let mut props = styles(n);
    props.retain(|(k, _)| k != key);
    if !v.is_empty() {
        props.push((key.into(), v.into()))
    }
    let raw = props
        .into_iter()
        .map(|(k, v)| format!("{k}: {v};"))
        .collect::<Vec<_>>()
        .join(" ");
    dom::attr(n, "style", Some(&raw), c)
}
fn get(_: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let (o, id, kind) = source(a)?;
    let p = page(c);
    let n = p.node(id);
    if let Some(prop) = a[1].as_string() {
        let key = prop.to_std_string_escaped();
        match kind {
            "dataset" => {
                if let Some(v) = n.attr(&format!("data-{}", hyphen(&key))) {
                    return Ok(js(v));
                }
            }
            "classList" => {
                if key == "length" {
                    return Ok(tokens(n).len().into());
                }
                if key == "value" {
                    return Ok(js(n.attr("class").unwrap_or_default()));
                }
                if let Ok(i) = key.parse::<usize>() {
                    return Ok(tokens(n).get(i).map(js).unwrap_or_default());
                }
            }
            _ => {
                if key == "cssText" {
                    return Ok(js(n.attr("style").unwrap_or_default()));
                }
                if key == "length" {
                    return Ok(styles(n).len().into());
                }
                if !o.has_property(prop, c)? {
                    return Ok(js(read_property(n, &hyphen(&key), kind, c)
                        .trim_end_matches("!important")
                        .trim_end()));
                }
            }
        }
    }
    o.get(a[1].to_property_key(c)?, c)
}
fn set(_: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let (_, id, kind) = source(a)?;
    let key = arg(a, 1, c)?;
    let v = arg(a, 2, c)?;
    let p = page(c);
    let n = p.node(id);
    match kind {
        "dataset" => {
            if key
                .as_bytes()
                .windows(2)
                .any(|s| s[0] == b'-' && s[1].is_ascii_lowercase())
            {
                return Err(err("SyntaxError", "Invalid dataset key", c));
            }
            dom::attr(n, &format!("data-{}", hyphen(&key)), Some(&v), c)?
        }
        "computed" => {
            return Err(err(
                "NoModificationAllowedError",
                "Computed styles are read-only",
                c,
            ));
        }
        "style" if key == "cssText" => dom::attr(n, "style", Some(&v), c)?,
        "style" => style_set(n, &hyphen(&key), &v, c)?,
        _ if key == "value" => dom::attr(n, "class", Some(&v), c)?,
        _ => return Ok(false.into()),
    }
    Ok(true.into())
}
fn tokens_call(id: NodeId, k: &str, a: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    let n = p.node(id);
    let mut v = tokens(n);
    match k {
        "toString" => return Ok(js(n.attr("class").unwrap_or_default())),
        "item" => {
            return Ok(v
                .get(a.get_or_undefined(0).to_u32(c)? as usize)
                .map(js)
                .unwrap_or_else(JsValue::null));
        }
        "values" => return web::iterator(v.iter().map(js).collect(), c),
        "contains" => return Ok(v.contains(&arg(a, 0, c)?).into()),
        _ => {}
    }
    let count = match k {
        "toggle" => 1,
        "replace" => 2,
        _ => a.len(),
    };
    required(a, count)?;
    let mut keys = vec![];
    for val in &a[..count] {
        let key = text(val, c)?;
        if key.is_empty() {
            return Err(err("SyntaxError", "Empty token", c));
        }
        if key.chars().any(|ch| ch.is_ascii_whitespace()) {
            return Err(err("InvalidCharacterError", "Whitespace in token", c));
        }
        keys.push(key)
    }
    let mut result = JsValue::undefined();
    match k {
        "add" => {
            for key in keys {
                if !v.contains(&key) {
                    v.push(key)
                }
            }
        }
        "remove" => v.retain(|s| !keys.contains(s)),
        "toggle" => {
            let has = v.contains(&keys[0]);
            let add = a.get(1).map_or(!has, JsValue::to_boolean);
            if has == add {
                return Ok(has.into());
            }
            if add {
                v.push(keys[0].clone())
            } else {
                v.retain(|s| s != &keys[0])
            }
            result = add.into()
        }
        "replace" => {
            let Some(i) = v.iter().position(|s| s == &keys[0]) else {
                return Ok(false.into());
            };
            if !v.contains(&keys[1]) {
                v[i] = keys[1].clone()
            } else if keys[0] != keys[1] {
                v.remove(i);
            }
            result = true.into();
        }
        _ => {}
    }
    dom::attr(n, "class", Some(&v.join(" ")), c)?;
    Ok(result)
}
pub(crate) fn facade(id: NodeId, kind: &'static str, c: &mut Context) -> Ret {
    let p = page(c);
    if let Some(w) = p.facades.borrow().get(&(id, kind)) {
        return Ok(w.clone().into());
    }
    let target = JsObject::from_proto_and_data(
        Some(c.intrinsics().constructors().object().prototype()),
        Access { node: id, kind },
    )
    .upcast();
    if kind == "classList" {
        for key in [
            "add", "remove", "contains", "toggle", "item", "replace", "toString", "values",
        ] {
            let cb = fun(
                key,
                1,
                NativeFunction::from_copy_closure(move |_, a, c| tokens_call(id, key, a, c)),
                c,
            );
            if key == "values" {
                target.create_data_property_or_throw(JsSymbol::iterator(), cb.clone(), c)?;
            }
            define(&target, key, cb, true, c)?
        }
    }
    if matches!(kind, "style" | "computed") {
        for key in [
            "setProperty",
            "getPropertyValue",
            "removeProperty",
            "getPropertyPriority",
        ] {
            let cb = fun(
                key,
                1,
                NativeFunction::from_copy_closure(move |_, a, c| {
                    let p = page(c);
                    let n = p.node(id);
                    let name = arg(a, 0, c)?;
                    if kind == "computed" && matches!(key, "setProperty" | "removeProperty") {
                        return Err(err(
                            "NoModificationAllowedError",
                            "Computed styles are read-only",
                            c,
                        ));
                    }
                    let name = if name.starts_with("--") {
                        name
                    } else {
                        name.to_ascii_lowercase()
                    };
                    let prior = read_property(n, &name, kind, c);
                    if key == "setProperty" {
                        let mut value = arg(a, 1, c)?;
                        if !value.is_empty() && a.len() > 2 && !a[2].is_null_or_undefined() {
                            let priority = arg(a, 2, c)?;
                            if priority.eq_ignore_ascii_case("important") {
                                value.push_str(" !important")
                            } else if !priority.is_empty() {
                                return void();
                            }
                        }
                        style_set(n, &name, &value, c)?;
                        return void();
                    }
                    if key == "removeProperty" {
                        style_set(n, &name, "", c)?
                    }
                    if key == "getPropertyPriority" {
                        return Ok(js(if prior.ends_with("!important") {
                            "important"
                        } else {
                            ""
                        }));
                    }
                    Ok(js(prior.trim_end_matches("!important").trim_end()))
                }),
                c,
            );
            define(&target, key, cb, true, c)?
        }
    }
    let mut proxy = JsProxy::builder(target).get(get).set(set);
    if kind == "dataset" {
        proxy = proxy
            .delete_property(|_, a, c| {
                let (_, id, _) = source(a)?;
                let key = arg(a, 1, c)?;
                dom::attr(page(c).node(id), &format!("data-{}", hyphen(&key)), None, c)?;
                Ok(true.into())
            })
            .own_keys(|_, a, c| {
                let (_, id, _) = source(a)?;
                let p = page(c);
                let attrs = p.node(id).attrs();
                Ok(array(
                    attrs.iter().filter_map(|a| {
                        a.name.local.strip_prefix("data-").map(|key| js(camel(key)))
                    }),
                    c,
                ))
            })
            .has(|_, a, c| {
                let (_, id, _) = source(a)?;
                let key = arg(a, 1, c)?;
                Ok(page(c)
                    .node(id)
                    .has_attr(&format!("data-{}", hyphen(&key)))
                    .into())
            })
            .get_own_property_descriptor(|_, a, c| {
                let (_, id, _) = source(a)?;
                let key = arg(a, 1, c)?;
                let Some(v) = page(c).node(id).attr(&format!("data-{}", hyphen(&key))) else {
                    return void();
                };
                let d = JsObject::with_object_proto(c.intrinsics());
                field(&d, "value", js(v), c)?;
                for k in ["writable", "enumerable", "configurable"] {
                    field(&d, k, true, c)?
                }
                Ok(d.into())
            });
    }
    let object: JsObject = proxy.build(c)?.into();
    p.facades.borrow_mut().insert((id, kind), object.clone());
    Ok(object.into())
}
