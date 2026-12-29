use super::*;
#[derive(Clone)]
pub(crate) struct Listener {
    target: JsObject,
    property: bool,
    kind: String,
    callback: JsObject,
    capture: bool,
    once: bool,
    passive: bool,
    removed: Rc<Cell<bool>>,
    signal: Option<JsObject>,
}
#[derive(Debug, Default, Trace, Finalize)]
#[boa_gc(unsafe_empty_trace)]
struct MouseData {
    client_x: i32,
    client_y: i32,
    screen_x: i32,
    screen_y: i32,
    button: i16,
    buttons: u16,
    shift: bool,
    ctrl: bool,
    alt: bool,
    meta: bool,
}
impl MouseData {
    fn new(opts: &JsValue, c: &mut Context) -> JsResult<Self> {
        Ok(Self {
            client_x: value_opt(opts, "clientX", c)?.to_i32(c)?,
            client_y: value_opt(opts, "clientY", c)?.to_i32(c)?,
            screen_x: value_opt(opts, "screenX", c)?.to_i32(c)?,
            screen_y: value_opt(opts, "screenY", c)?.to_i32(c)?,
            button: value_opt(opts, "button", c)?.to_i32(c)? as i16,
            buttons: value_opt(opts, "buttons", c)?.to_u32(c)? as u16,
            shift: bool_opt(opts, "shiftKey", c)?,
            ctrl: bool_opt(opts, "ctrlKey", c)?,
            alt: bool_opt(opts, "altKey", c)?,
            meta: bool_opt(opts, "metaKey", c)?,
        })
    }
}
#[derive(Debug, Trace, Finalize, JsData, Default)]
struct Event {
    kind: String,
    bubbles: bool,
    cancelable: bool,
    composed: bool,
    detail: JsValue,
    mouse: MouseData,
    stamp: f64,
    phase: u32,
    target: Option<JsObject>,
    current: Option<JsObject>,
    path: Vec<JsObject>,
    canceled: bool,
    stopped: bool,
    immediate: bool,
    passive: bool,
}
#[derive(Debug, Trace, Finalize, JsData, Default)]
struct Signal {
    reason: Option<JsValue>,
}
#[derive(Debug, Trace, Finalize, JsData)]
struct Controller(JsObject);
pub(crate) fn reason(o: &JsObject) -> Option<JsValue> {
    o.downcast_ref::<Signal>().and_then(|s| s.reason.clone())
}
pub(crate) fn as_signal(v: &JsValue) -> JsResult<Option<JsObject>> {
    if v.is_null_or_undefined() {
        return Ok(None);
    }
    let o = obj(v)?;
    if !o.is::<Signal>() {
        return Err(typ("Invalid AbortSignal"));
    }
    Ok(Some(o))
}
fn construct(k: &'static str, _: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    if k == "DOMException" {
        let msg = if a.first().is_none_or(JsValue::is_undefined) {
            String::new()
        } else {
            arg(a, 0, c)?
        };
        let name = if a.get(1).is_none_or(JsValue::is_undefined) {
            "Error".into()
        } else {
            arg(a, 1, c)?
        };
        return exception(&name, &msg, c);
    }
    if k == "EventTarget" {
        return Ok(JsObject::from_proto_and_data(Some(page(c).proto(k)), ())
            .upcast()
            .into());
    }
    if k == "AbortController" {
        return Ok(instance(
            k,
            Controller(instance("AbortSignal", Signal::default(), c)),
            c,
        )
        .into());
    }
    required(a, 1)?;
    let opts = a.get_or_undefined(1);
    let kind = arg(a, 0, c)?;
    let detail = match k {
        "SubmitEvent" => {
            let x = value_opt(opts, "submitter", c)?;
            if x.is_null_or_undefined() {
                JsValue::null()
            } else {
                dom::id(&x)?;
                x
            }
        }
        "CustomEvent" => {
            let d = value_opt(opts, "detail", c)?;
            if d.is_undefined() { JsValue::null() } else { d }
        }
        "MouseEvent" => value_opt(opts, "detail", c)?.to_i32(c)?.into(),
        _ => JsValue::null(),
    };
    let e = Event {
        kind,
        mouse: if k == "MouseEvent" {
            MouseData::new(opts, c)?
        } else {
            MouseData::default()
        },
        bubbles: bool_opt(opts, "bubbles", c)?,
        composed: bool_opt(opts, "composed", c)?,
        cancelable: bool_opt(opts, "cancelable", c)?,
        detail,
        stamp: page(c).clock.get() as f64,
        current: None,
        target: None,
        path: vec![],
        ..Event::default()
    };
    Ok(instance(k, e, c).into())
}
fn read(k: &str, t: &JsValue, _: &[JsValue], c: &mut Context) -> Ret {
    let o = obj(t)?;
    let e = o
        .downcast_ref::<Event>()
        .ok_or_else(|| typ("Expected Event"))?;
    let asv = |v: &Option<JsObject>| v.clone().map(JsValue::from).unwrap_or_else(JsValue::null);
    Ok(match k {
        "type" => js(&e.kind),
        "bubbles" => e.bubbles.into(),
        "composed" => e.composed.into(),
        "detail" | "submitter" => e.detail.clone(),
        "clientX" | "x" => e.mouse.client_x.into(),
        "clientY" | "y" => e.mouse.client_y.into(),
        "screenX" => e.mouse.screen_x.into(),
        "screenY" => e.mouse.screen_y.into(),
        "button" => i32::from(e.mouse.button).into(),
        "buttons" => u32::from(e.mouse.buttons).into(),
        "shiftKey" => e.mouse.shift.into(),
        "ctrlKey" => e.mouse.ctrl.into(),
        "altKey" => e.mouse.alt.into(),
        "metaKey" => e.mouse.meta.into(),
        "target" | "srcElement" => asv(&e.target),
        "currentTarget" => asv(&e.current),
        "cancelable" => e.cancelable.into(),
        "defaultPrevented" => e.canceled.into(),
        "cancelBubble" => e.stopped.into(),
        "returnValue" => (!e.canceled).into(),
        "timeStamp" => e.stamp.into(),
        "eventPhase" => e.phase.into(),
        "composedPath" => {
            let p = page(c);
            let viewer = e
                .current
                .as_ref()
                .and_then(|o| dom::id(&o.clone().into()).ok())
                .unwrap_or(p.root());
            array(
                e.path
                    .iter()
                    .filter(|o| {
                        dom::id(&(*o).clone().into())
                            .map_or(true, |id| shadow::visible(&p, id, viewer))
                    })
                    .cloned()
                    .map(JsValue::from),
                c,
            )
        }
        _ => false.into(),
    })
}
fn control(k: &str, t: &JsValue, _: &[JsValue], _: &mut Context) -> Ret {
    let o = obj(t)?;
    let mut e = o
        .downcast_mut::<Event>()
        .ok_or_else(|| typ("Expected Event"))?;
    match k {
        "preventDefault" => {
            if e.cancelable && !e.passive {
                e.canceled = true
            }
        }
        "stopPropagation" => e.stopped = true,
        _ => {
            e.immediate = true;
            e.stopped = true
        }
    }
    void()
}
fn invoke(
    target: &JsObject,
    event: &JsObject,
    kind: &str,
    phase: u32,
    capture: bool,
    c: &mut Context,
) -> JsResult<()> {
    let p = page(c);
    {
        let mut e = event.downcast_mut::<Event>().expect("Event");
        e.current = Some(target.clone());
        e.phase = phase;
        if let Some(origin) = e.path.first().and_then(|o| dom::id(&o.clone().into()).ok()) {
            let viewer = dom::id(&target.clone().into()).unwrap_or(p.root());
            let adjusted = shadow::retarget(&p, origin, viewer);
            e.target = Some(dom::wrap(adjusted, c));
            if adjusted == viewer && viewer != p.root() {
                e.phase = 2
            }
        }
    }
    let listeners: Vec<_> = p
        .listeners
        .borrow()
        .iter()
        .filter(|l| l.target == *target && l.kind == kind && l.capture == capture)
        .cloned()
        .collect();
    for l in listeners {
        if event.downcast_ref::<Event>().expect("Event").immediate {
            break;
        }
        if l.removed.get() || l.signal.as_ref().and_then(reason).is_some() {
            continue;
        }
        if l.once {
            l.removed.set(true)
        }
        event.downcast_mut::<Event>().expect("Event").passive = l.passive;
        let args = [event.clone().into()];
        let result = if l.property {
            let callback = p
                .listeners
                .borrow()
                .iter()
                .find(|x| Rc::ptr_eq(&x.removed, &l.removed))
                .map(|x| x.callback.clone());
            let Some(f) = callback else { continue };
            f.call(&target.clone().into(), &args, c)
        } else if l.callback.is_callable() {
            l.callback.call(&target.clone().into(), &args, c)
        } else {
            l.callback.get(js_string!("handleEvent"), c).and_then(|f| {
                f.as_callable()
                    .ok_or_else(|| typ("Missing handleEvent"))?
                    .call(&l.callback.clone().into(), &args, c)
            })
        };
        event.downcast_mut::<Event>().expect("Event").passive = false;
        match result {
            Ok(v) if l.property && v.as_boolean() == Some(false) => {
                control("preventDefault", &event.clone().into(), &[], c)?;
            }
            Err(e) => p.record(e),
            _ => {}
        }
    }
    p.listeners.borrow_mut().retain(|l| !l.removed.get());
    Ok(())
}
fn legacy_set(key: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let flag = a.get_or_undefined(0).to_boolean();
    match (key, flag) {
        ("cancelBubble", true) => control("stopPropagation", t, a, c),
        ("returnValue", false) => control("preventDefault", t, a, c),
        _ => void(),
    }
}
pub(crate) fn exception(name: &str, message: &str, c: &mut Context) -> Ret {
    let o = instance("DOMException", (), c);
    let code = match name {
        "HierarchyRequestError" => 3,
        "InvalidCharacterError" => 5,
        "NoModificationAllowedError" => 7,
        "NotFoundError" => 8,
        "NotSupportedError" => 9,
        "InvalidStateError" => 11,
        "SyntaxError" => 12,
        "NamespaceError" => 14,
        "AbortError" => 20,
        "TimeoutError" => 23,
        _ => 0,
    };
    for (k, v) in [
        ("name", js(name)),
        ("message", js(message)),
        ("code", code.into()),
    ] {
        define(&o, k, v, false, c)?
    }
    Ok(o.into())
}
fn handler_get(key: &str, t: &JsValue, _: &[JsValue], c: &mut Context) -> Ret {
    let target = obj(t)?;
    let p = page(c);
    let value = p
        .listeners
        .borrow()
        .iter()
        .find(|l| l.property && l.kind == key[2..] && l.target == target)
        .map(|l| JsValue::from(l.callback.clone()));
    Ok(value.unwrap_or_else(JsValue::null))
}
fn handler_set(key: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let target = obj(t)?;
    let kind = &key[2..];
    let p = page(c);
    let mut listeners = p.listeners.borrow_mut();
    let pos = listeners
        .iter()
        .position(|l| l.property && l.kind == kind && l.target == target);
    if let Some(callback) = a.get_or_undefined(0).as_callable() {
        if let Some(i) = pos {
            listeners[i].callback = callback
        } else {
            if listeners.len() >= 16384 {
                return Err(range("Listener limit"));
            }
            listeners.push(Listener {
                property: true,
                target,
                kind: kind.into(),
                callback,
                capture: false,
                once: false,
                passive: false,
                removed: Rc::new(Cell::new(false)),
                signal: None,
            })
        }
    } else if let Some(i) = pos {
        listeners.remove(i).removed.set(true)
    }
    void()
}
pub(crate) fn simple_event(class: &str, kind: &str, c: &Context) -> JsObject {
    instance(
        class,
        Event {
            kind: kind.into(),
            stamp: page(c).clock.get() as f64,
            detail: JsValue::null(),
            mouse: MouseData::default(),
            current: None,
            target: None,
            path: vec![],
            ..Event::default()
        },
        c,
    )
}
pub(crate) fn extendable(kind: &str, c: &Context) -> JsObject {
    simple_event(
        if kind == "fetch" {
            "FetchEvent"
        } else {
            "ExtendableEvent"
        },
        kind,
        c,
    )
}
pub(crate) fn message(c: &Context) -> JsObject {
    simple_event("Event", "message", c)
}
pub(crate) fn dispatch(target: JsObject, event: JsObject, c: &mut Context) -> JsResult<bool> {
    let p = page(c);
    if p.depth.get() >= 64 {
        return Err(range("Event depth exceeded"));
    }
    let mut path = vec![target.clone()];
    if let Ok(id) = dom::id(&target.clone().into()) {
        let composed = event.downcast_ref::<Event>().is_some_and(|e| e.composed);
        let origin = shadow::root(&p, id);
        let mut current = id;
        loop {
            if current == origin && !composed && shadow::info(&p, current).is_some() {
                break;
            }
            let Some(parent) =
                shadow::assigned(&p, current).or_else(|| shadow::parent(&p, current))
            else {
                break;
            };
            path.push(dom::wrap(parent, c));
            current = parent;
            if path.len() > 2048 {
                return Err(range("Composed path limit"));
            }
        }
        if path.last() == Some(&dom::wrap(p.root(), c)) {
            path.push(c.global_object())
        }
    }
    let (kind, bubbles) = {
        let mut e = event
            .downcast_mut::<Event>()
            .ok_or_else(|| typ("Expected Event"))?;
        if !e.path.is_empty() {
            return Err(err("InvalidStateError", "Already dispatching", c));
        }
        e.target = Some(target.clone());
        e.path = path.clone();
        (e.kind.clone(), e.bubbles)
    };
    p.depth.set(p.depth.get() + 1);
    let result = (|| {
        let stopped = || event.downcast_ref::<Event>().expect("Event").stopped;
        for node in path.iter().skip(1).rev() {
            if stopped() {
                break;
            }
            invoke(node, &event, &kind, 1, true, c)?
        }
        if !stopped() {
            invoke(&target, &event, &kind, 2, true, c)?;
            if !stopped() {
                invoke(&target, &event, &kind, 2, false, c)?
            }
        }
        {
            for node in path.iter().skip(1) {
                if !bubbles {
                    let Ok(viewer) = dom::id(&node.clone().into()) else {
                        continue;
                    };
                    let Ok(origin) = dom::id(&target.clone().into()) else {
                        continue;
                    };
                    if shadow::retarget(&p, origin, viewer) != viewer {
                        continue;
                    }
                }
                if stopped() {
                    break;
                }
                invoke(node, &event, &kind, 3, false, c)?
            }
        }
        Ok(!event.downcast_ref::<Event>().expect("Event").canceled)
    })();
    p.depth.set(p.depth.get() - 1);
    let mut e = event.downcast_mut::<Event>().expect("Event");
    e.current = None;
    e.phase = 0;
    e.path.clear();
    e.stopped = false;
    e.immediate = false;
    e.passive = false;
    result
}
pub(crate) fn submit(
    target: JsObject,
    submitter: Option<NodeId>,
    c: &mut Context,
) -> JsResult<bool> {
    let e = instance(
        "SubmitEvent",
        Event {
            kind: "submit".into(),
            bubbles: true,
            cancelable: true,
            detail: submitter
                .map(|id| JsValue::from(dom::wrap(id, c)))
                .unwrap_or_else(JsValue::null),
            mouse: MouseData::default(),
            stamp: page(c).clock.get() as f64,
            current: None,
            target: None,
            path: vec![],
            ..Event::default()
        },
        c,
    );
    dispatch(target, e, c)
}
pub(crate) fn fire(
    target: JsObject,
    kind: &str,
    bubbles: bool,
    cancelable: bool,
    c: &mut Context,
) -> JsResult<bool> {
    let e = instance(
        if kind == "click" {
            "MouseEvent"
        } else {
            "Event"
        },
        Event {
            kind: kind.into(),
            bubbles,
            cancelable,
            composed: matches!(kind, "click" | "input" | "focus" | "blur"),
            detail: 0.into(),
            mouse: MouseData::default(),
            stamp: page(c).clock.get() as f64,
            current: None,
            target: None,
            path: vec![],
            ..Event::default()
        },
        c,
    );
    dispatch(target, e, c)
}
fn listen(name: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let target = if t.is_null_or_undefined() {
        c.global_object()
    } else {
        obj(t)?
    };
    if name == "dispatchEvent" {
        return Ok(dispatch(target, obj(a.get_or_undefined(0))?, c)?.into());
    }
    required(a, 2)?;
    if a[1].is_null_or_undefined() {
        return void();
    }
    let kind = arg(a, 0, c)?;
    let callback = obj(&a[1])?;
    let opts = a.get_or_undefined(2);
    let capture = if opts.is_object() {
        bool_opt(opts, "capture", c)?
    } else {
        opts.to_boolean()
    };
    let p = page(c);
    let matches = |l: &Listener| {
        !l.property
            && !l.removed.get()
            && l.target == target
            && l.kind == kind
            && l.callback == callback
            && l.capture == capture
    };
    if name == "removeEventListener" {
        for l in p.listeners.borrow().iter().filter(|l| matches(l)) {
            l.removed.set(true)
        }
        p.listeners.borrow_mut().retain(|l| !l.removed.get());
        return void();
    }
    let once = bool_opt(opts, "once", c)?;
    let passive = bool_opt(opts, "passive", c)?;
    let signal = as_signal(&value_opt(opts, "signal", c)?)?;
    if signal.as_ref().and_then(reason).is_some() || p.listeners.borrow().iter().any(matches) {
        return void();
    }
    if p.listeners.borrow().len() >= 16384 {
        return Err(range("Listener limit"));
    }
    p.listeners.borrow_mut().push(Listener {
        property: false,
        target,
        kind,
        callback,
        capture,
        once,
        passive,
        removed: Rc::new(Cell::new(false)),
        signal,
    });
    void()
}
fn signal_op(k: &str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let o = obj(t)?;
    if matches!(k, "signal" | "abort") {
        let signal = o
            .downcast_ref::<Controller>()
            .ok_or_else(|| typ("Invalid controller"))?
            .0
            .clone();
        if k == "signal" {
            return Ok(signal.into());
        }
        if reason(&signal).is_none() {
            let v = a.get_or_undefined(0);
            let why = if v.is_undefined() {
                err("AbortError", "Operation aborted", c).into_opaque(c)?
            } else {
                v.clone()
            };
            signal.downcast_mut::<Signal>().expect("signal").reason = Some(why);
            tasks::abort_fetches(&signal, c)?;
            page(c)
                .listeners
                .borrow_mut()
                .retain(|l| l.signal.as_ref() != Some(&signal));
            fire(signal, "abort", false, false, c)?;
        }
        return void();
    }
    let why = reason(&o);
    if k == "aborted" {
        return Ok(why.is_some().into());
    }
    if k == "throwIfAborted" {
        if let Some(reason) = why {
            return Err(JsError::from_opaque(reason));
        }
        return void();
    }
    Ok(why.unwrap_or_default())
}
pub(crate) fn install(c: &mut Context) -> JsResult<()> {
    let et = class("EventTarget", None, Some((0, construct)), c)?;
    for o in [&et, &c.global_object()] {
        methods(
            o,
            &[
                ("addEventListener", 2),
                ("removeEventListener", 2),
                ("dispatchEvent", 1),
            ],
            listen,
            c,
        )?
    }
    let ev = class("Event", None, Some((1, construct)), c)?;
    let submit = class("SubmitEvent", Some("Event"), Some((1, construct)), c)?;
    access(&submit, &["submitter"], read, None, c)?;
    let custom = class("CustomEvent", Some("Event"), Some((1, construct)), c)?;
    access(
        &ev,
        &[
            "type",
            "bubbles",
            "cancelable",
            "composed",
            "defaultPrevented",
            "target",
            "srcElement",
            "currentTarget",
            "timeStamp",
            "eventPhase",
            "isTrusted",
        ],
        read,
        None,
        c,
    )?;
    access(
        &ev,
        &["cancelBubble", "returnValue"],
        read,
        Some(legacy_set),
        c,
    )?;
    access(&custom, &["detail"], read, None, c)?;
    let mouse = class("MouseEvent", Some("Event"), Some((1, construct)), c)?;
    access(
        &mouse,
        &[
            "detail", "clientX", "clientY", "x", "y", "screenX", "screenY", "button", "buttons",
            "shiftKey", "ctrlKey", "altKey", "metaKey",
        ],
        read,
        None,
        c,
    )?;
    let ex = class("DOMException", None, Some((0, construct)), c)?;
    let _ = ex.set_prototype(Some(c.intrinsics().constructors().error().prototype()));
    for o in [&et, &c.global_object()] {
        access(
            o,
            &[
                "onclick",
                "ondblclick",
                "onchange",
                "oninput",
                "onbeforeinput",
                "oninvalid",
                "onsubmit",
                "onreset",
                "onfocus",
                "onblur",
                "onload",
                "onopen",
                "onclose",
                "onloadstart",
                "onloadend",
                "onprogress",
                "onerror",
                "onabort",
                "onreadystatechange",
                "onkeydown",
                "onkeyup",
                "onmousedown",
                "onmouseup",
                "onmousemove",
                "onpointerdown",
                "onpointerup",
                "onscroll",
                "onresize",
                "onmessage",
                "onfetch",
                "oninstall",
                "onactivate",
                "oncontrollerchange",
                "onslotchange",
            ],
            handler_get,
            Some(handler_set),
            c,
        )?;
    }
    methods(
        &ev,
        &[
            ("preventDefault", 0),
            ("stopPropagation", 0),
            ("stopImmediatePropagation", 0),
        ],
        control,
        c,
    )?;
    methods(&ev, &[("composedPath", 0)], read, c)?;
    for (k, v) in [
        ("NONE", 0),
        ("CAPTURING_PHASE", 1),
        ("AT_TARGET", 2),
        ("BUBBLING_PHASE", 3),
    ] {
        define(&ev, k, v, false, c)?;
        define(
            &obj(&ev.get(js_string!("constructor"), c)?)?,
            k,
            v,
            false,
            c,
        )?
    }
    let sig = class("AbortSignal", Some("EventTarget"), None, c)?;
    let ctl = class("AbortController", None, Some((0, construct)), c)?;
    methods(&ctl, &[("abort", 0)], signal_op, c)?;
    access(&ctl, &["signal"], signal_op, None, c)?;
    access(&sig, &["aborted", "reason"], signal_op, None, c)?;
    methods(&sig, &[("throwIfAborted", 0)], signal_op, c)
}
