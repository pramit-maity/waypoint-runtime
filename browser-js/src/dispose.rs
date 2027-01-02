//! Explicit cleanup stacks. Callbacks run outside object borrows.
mod async_stack;
mod suppressed;
use boa_engine::{
    Context, JsData, JsError, JsNativeError, JsObject, JsResult, JsSymbol, JsValue, NativeFunction,
    class::{Class, ClassBuilder},
    js_string,
    object::FunctionObjectBuilder,
    property::{Attribute, PropertyDescriptor},
};
use boa_gc::{Finalize, Trace};

#[derive(Debug, Trace, Finalize, JsData)]
struct Task {
    call: JsObject,
    fallback: bool,
    receiver: JsValue,
    args: Vec<JsValue>,
}

#[derive(Debug, Trace, Finalize, JsData, Default)]
struct Stack<const ASYNC: bool> {
    tasks: Vec<Task>,
    disposed: bool,
}
fn invalid() -> JsError {
    JsNativeError::typ()
        .with_message("Invalid DisposableStack receiver")
        .into()
}
fn closed() -> JsError {
    JsNativeError::reference()
        .with_message("DisposableStack already disposed")
        .into()
}
fn stack<const ASYNC: bool>(v: &JsValue, active: bool) -> JsResult<JsObject> {
    let obj = v.as_object().ok_or_else(invalid)?;
    let disposed = obj
        .downcast_ref::<Stack<ASYNC>>()
        .ok_or_else(invalid)?
        .disposed;
    if active && disposed {
        return Err(closed());
    }
    Ok(obj)
}
fn push<const ASYNC: bool>(this: &JsObject, task: Task) -> JsResult<()> {
    let mut target = this.downcast_mut::<Stack<ASYNC>>().ok_or_else(invalid)?;
    if target.disposed {
        return Err(closed());
    }
    target.tasks.push(task);
    Ok(())
}
fn add<const ASYNC: bool>(
    this: &JsValue,
    args: &[JsValue],
    ctx: &mut Context,
) -> JsResult<JsValue> {
    let obj = stack::<ASYNC>(this, true)?;
    let value = args.first().cloned().unwrap_or_default();
    if !value.is_null_or_undefined() {
        let resource = value
            .as_object()
            .ok_or_else(|| JsNativeError::typ().with_message("Expected a disposable object"))?;
        let async_call = if ASYNC {
            resource.get(JsSymbol::async_dispose(), ctx)?
        } else {
            JsValue::undefined()
        };
        let fallback = async_call.is_null_or_undefined();
        let call = if fallback {
            resource.get(JsSymbol::dispose(), ctx)?
        } else {
            async_call
        };
        let call = call
            .as_callable()
            .ok_or_else(|| JsNativeError::typ().with_message("Missing Symbol.dispose method"))?;
        push::<ASYNC>(
            &obj,
            Task {
                call,
                fallback,
                receiver: value.clone(),
                args: vec![],
            },
        )?;
    }
    Ok(value)
}
fn adopt<const ASYNC: bool, const DEFER: bool>(
    this: &JsValue,
    args: &[JsValue],
    _: &mut Context,
) -> JsResult<JsValue> {
    let obj = stack::<ASYNC>(this, true)?;
    let call = args
        .get(if DEFER { 0 } else { 1 })
        .and_then(JsValue::as_callable)
        .ok_or_else(|| JsNativeError::typ().with_message("Expected cleanup function"))?;
    let value = if DEFER {
        JsValue::undefined()
    } else {
        args.first().cloned().unwrap_or_default()
    };
    push::<ASYNC>(
        &obj,
        Task {
            call,
            fallback: false,
            receiver: JsValue::undefined(),
            args: if DEFER { vec![] } else { vec![value.clone()] },
        },
    )?;
    Ok(value)
}
fn take<const ASYNC: bool>(obj: &JsObject) -> JsResult<Vec<Task>> {
    let mut state = obj.downcast_mut::<Stack<ASYNC>>().ok_or_else(invalid)?;
    state.disposed = true;
    Ok(std::mem::take(&mut state.tasks))
}
fn move_stack<const ASYNC: bool>(
    this: &JsValue,
    _: &[JsValue],
    ctx: &mut Context,
) -> JsResult<JsValue> {
    let tasks = take::<ASYNC>(&stack::<ASYNC>(this, true)?)?;
    Ok(Stack::<ASYNC>::from_data(
        Stack {
            tasks,
            disposed: false,
        },
        ctx,
    )?
    .into())
}
fn dispose(this: &JsValue, _: &[JsValue], ctx: &mut Context) -> JsResult<JsValue> {
    let tasks = take::<false>(&stack::<false>(this, false)?)?;
    let mut thrown: Option<JsError> = None;
    for task in tasks.into_iter().rev() {
        if let Err(e) = task.call.call(&task.receiver, &task.args, ctx) {
            thrown = Some(if let Some(previous) = thrown {
                let current = e.into_opaque(ctx)?;
                let prior = previous.into_opaque(ctx)?;
                let err = ctx.suppression_error(current, prior)?;
                JsError::from_opaque(err.into())
            } else {
                e
            });
        }
    }
    if let Some(e) = thrown {
        return Err(e);
    }
    Ok(JsValue::undefined())
}
impl<const ASYNC: bool> Class for Stack<ASYNC> {
    const NAME: &'static str = if ASYNC {
        "AsyncDisposableStack"
    } else {
        "DisposableStack"
    };
    const ATTRIBUTES: Attribute = Attribute::WRITABLE.union(Attribute::CONFIGURABLE);
    fn data_constructor(_: &JsValue, _: &[JsValue], _: &mut Context) -> JsResult<Self> {
        Ok(Self::default())
    }
    fn init(b: &mut ClassBuilder<'_>) -> JsResult<()> {
        let get = FunctionObjectBuilder::new(
            b.context().realm(),
            NativeFunction::from_copy_closure(|this, _, _| {
                let obj = stack::<ASYNC>(this, false)?;
                let flag = obj
                    .downcast_ref::<Stack<ASYNC>>()
                    .ok_or_else(invalid)?
                    .disposed;
                Ok(flag.into())
            }),
        )
        .name(js_string!("get disposed"))
        .constructor(false)
        .build();
        b.method(
            js_string!("use"),
            1,
            NativeFunction::from_fn_ptr(add::<ASYNC>),
        )
        .method(
            js_string!("adopt"),
            2,
            NativeFunction::from_fn_ptr(adopt::<ASYNC, false>),
        )
        .method(
            js_string!("defer"),
            1,
            NativeFunction::from_fn_ptr(adopt::<ASYNC, true>),
        )
        .method(
            js_string!("move"),
            0,
            NativeFunction::from_fn_ptr(move_stack::<ASYNC>),
        )
        .method(
            if ASYNC {
                js_string!("disposeAsync")
            } else {
                js_string!("dispose")
            },
            0,
            NativeFunction::from_fn_ptr(if ASYNC {
                async_stack::dispose_async
            } else {
                dispose
            }),
        )
        .accessor(
            js_string!("disposed"),
            Some(get),
            None,
            Attribute::CONFIGURABLE,
        )
        .property(
            JsSymbol::to_string_tag(),
            boa_engine::JsString::from(Self::NAME),
            Attribute::CONFIGURABLE,
        );
        Ok(())
    }
}
pub(crate) fn install(ctx: &mut Context) -> JsResult<()> {
    suppressed::install(ctx)?;
    register::<false>(ctx)?;
    register::<true>(ctx)
}
fn register<const ASYNC: bool>(ctx: &mut Context) -> JsResult<()> {
    ctx.register_global_class::<Stack<ASYNC>>()?;
    let proto = ctx
        .get_global_class::<Stack<ASYNC>>()
        .expect("stack installed")
        .prototype();
    let dispose = proto.get(
        if ASYNC {
            js_string!("disposeAsync")
        } else {
            js_string!("dispose")
        },
        ctx,
    )?;
    proto.define_property_or_throw(
        if ASYNC {
            JsSymbol::async_dispose()
        } else {
            JsSymbol::dispose()
        },
        PropertyDescriptor::builder()
            .value(dispose)
            .writable(true)
            .enumerable(false)
            .configurable(true),
        ctx,
    )?;
    Ok(())
}
