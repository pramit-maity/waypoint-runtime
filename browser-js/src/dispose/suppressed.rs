use super::*;
use boa_engine::JsArgs;
pub(super) fn install(c: &mut Context) -> JsResult<()> {
    let error = c.intrinsics().constructors().error();
    let proto = JsObject::from_proto_and_data(Some(error.prototype()), ()).upcast();
    let parent = error.constructor();
    let ctor = FunctionObjectBuilder::new(
        c.realm(),
        NativeFunction::from_fn_ptr(|target, a, c| {
            let message = a.get_or_undefined(2);
            let err =
                c.suppression_error(a.get_or_undefined(0).clone(), a.get_or_undefined(1).clone())?;
            if let Some(t) = target.as_object()
                && let Some(p) = t.get(js_string!("prototype"), c)?.as_object()
            {
                let _changed = err.set_prototype(Some(p));
            }
            if message.is_undefined() {
                err.delete_property_or_throw(js_string!("message"), c)?;
            } else {
                let msg = message.to_string(c)?;
                err.define_property_or_throw(
                    js_string!("message"),
                    PropertyDescriptor::builder()
                        .value(msg)
                        .writable(true)
                        .configurable(true)
                        .enumerable(false),
                    c,
                )?;
            }
            Ok(err.into())
        }),
    )
    .name(js_string!("SuppressedError"))
    .length(3)
    .constructor(true)
    .build();
    let _changed = ctor.set_prototype(Some(parent));
    ctor.define_property_or_throw(
        js_string!("prototype"),
        PropertyDescriptor::builder()
            .value(proto.clone())
            .writable(false)
            .enumerable(false)
            .configurable(false),
        c,
    )?;
    for (k, value) in [
        (
            js_string!("name"),
            JsValue::from(js_string!("SuppressedError")),
        ),
        (js_string!("message"), JsValue::from(js_string!(""))),
        (js_string!("constructor"), ctor.clone().into()),
    ] {
        proto.define_property_or_throw(
            k,
            PropertyDescriptor::builder()
                .value(value)
                .enumerable(false)
                .writable(true)
                .configurable(true),
            c,
        )?;
    }
    c.set_suppression_prototype(proto);
    c.register_global_property(
        js_string!("SuppressedError"),
        ctor,
        Attribute::CONFIGURABLE | Attribute::WRITABLE,
    )
}
