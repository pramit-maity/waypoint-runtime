use super::*;
pub type Ret = JsResult<JsValue>;
type Func = fn(&JsValue, &[JsValue], &mut Context) -> Ret;
type Named = fn(&'static str, &JsValue, &[JsValue], &mut Context) -> Ret;
pub fn typ(s: impl Into<String>) -> JsError {
    JsNativeError::typ().with_message(s.into()).into()
}
pub fn range(s: &'static str) -> JsError {
    JsNativeError::range().with_message(s).into()
}
pub fn err(name: &str, s: &str, c: &mut Context) -> JsError {
    events::exception(name, s, c).map_or_else(|e| e, JsError::from_opaque)
}
pub fn js(s: impl AsRef<str>) -> JsValue {
    JsString::from(s.as_ref()).into()
}
pub fn text(v: &JsValue, c: &mut Context) -> JsResult<String> {
    Ok(v.to_string(c)?.to_std_string_lossy())
}
pub fn arg(a: &[JsValue], i: usize, c: &mut Context) -> JsResult<String> {
    text(a.get_or_undefined(i), c)
}
pub fn obj(v: &JsValue) -> JsResult<JsObject> {
    v.as_object().ok_or_else(|| typ("Illegal invocation"))
}
pub fn bool_opt(v: &JsValue, key: &str, c: &mut Context) -> JsResult<bool> {
    Ok(value_opt(v, key, c)?.to_boolean())
}
pub fn value_opt(v: &JsValue, key: &str, c: &mut Context) -> Ret {
    if let Some(o) = v.as_object() {
        o.get(JsString::from(key), c)
    } else {
        void()
    }
}
pub fn define(
    o: &JsObject,
    k: &str,
    v: impl Into<JsValue>,
    write: bool,
    c: &mut Context,
) -> JsResult<()> {
    o.define_property_or_throw(
        JsString::from(k),
        PropertyDescriptor::builder()
            .value(v)
            .writable(write)
            .configurable(write)
            .enumerable(false),
        c,
    )?;
    Ok(())
}
pub fn field(o: &JsObject, k: &str, v: impl Into<JsValue>, c: &mut Context) -> JsResult<()> {
    o.create_data_property_or_throw(JsString::from(k), v, c)?;
    Ok(())
}
pub fn array(vals: impl IntoIterator<Item = JsValue>, c: &mut Context) -> JsValue {
    JsArray::from_iter(vals, c).into()
}
pub fn fun(name: &str, n: usize, f: NativeFunction, c: &Context) -> JsFunction {
    FunctionObjectBuilder::new(c.realm(), f)
        .name(JsString::from(name))
        .length(n)
        .constructor(false)
        .build()
}
pub fn method(o: &JsObject, name: &str, n: usize, f: Func, c: &mut Context) -> JsResult<()> {
    define(
        o,
        name,
        fun(name, n, NativeFunction::from_fn_ptr(f), c),
        true,
        c,
    )
}
pub fn methods(
    o: &JsObject,
    names: &[(&'static str, usize)],
    f: Named,
    c: &mut Context,
) -> JsResult<()> {
    for &(name, n) in names {
        let cb = NativeFunction::from_copy_closure(move |t, a, c| f(name, t, a, c));
        define(o, name, fun(name, n, cb, c), true, c)?;
    }
    Ok(())
}
pub fn access(
    o: &JsObject,
    names: &[&'static str],
    get: Named,
    set: Option<Named>,
    c: &mut Context,
) -> JsResult<()> {
    for &k in names {
        let getter = fun(
            &format!("get {k}"),
            0,
            NativeFunction::from_copy_closure(move |t, a, c| get(k, t, a, c)),
            c,
        );
        let mut d = PropertyDescriptor::builder()
            .get(getter)
            .enumerable(true)
            .configurable(true);
        if let Some(s) = set {
            d = d.set(fun(
                &format!("set {k}"),
                1,
                NativeFunction::from_copy_closure(move |t, a, c| s(k, t, a, c)),
                c,
            ));
        }
        o.define_property_or_throw(JsString::from(k), d, c)?;
    }
    Ok(())
}
pub fn class(
    name: &'static str,
    parent: Option<&str>,
    new: Option<(usize, Named)>,
    c: &mut Context,
) -> JsResult<JsObject> {
    let p = page(c);
    let proto = JsObject::with_object_proto(c.intrinsics());
    if let Some(parent) = parent {
        let _ = proto.set_prototype(Some(p.proto(parent)));
    }
    proto.define_property_or_throw(
        JsSymbol::to_string_tag(),
        PropertyDescriptor::builder()
            .value(js(name))
            .writable(false)
            .enumerable(false)
            .configurable(true),
        c,
    )?;
    let call = NativeFunction::from_copy_closure(move |target, a, c| {
        if target.is_undefined() {
            return Err(typ(format!("{name} requires new")));
        }
        new.ok_or_else(|| typ("Illegal constructor"))?.1(name, target, a, c)
    });
    let ctor = FunctionObjectBuilder::new(c.realm(), call)
        .name(JsString::from(name))
        .length(new.map_or(0, |v| v.0))
        .constructor(true)
        .build();
    define(&ctor, "prototype", proto.clone(), false, c)?;
    define(&proto, "constructor", ctor.clone(), true, c)?;
    define(&c.global_object(), name, ctor, true, c)?;
    p.prototypes.borrow_mut().insert(name, proto.clone());
    Ok(proto)
}
pub fn instance<T: boa_engine::object::NativeObject>(name: &str, data: T, c: &Context) -> JsObject {
    JsObject::from_proto_and_data(Some(page(c).proto(name)), data).upcast()
}
pub fn void() -> Ret {
    Ok(JsValue::undefined())
}
pub fn required(a: &[JsValue], count: usize) -> JsResult<()> {
    if a.len() < count {
        Err(typ(format!("Expected {count} arguments")))
    } else {
        Ok(())
    }
}
