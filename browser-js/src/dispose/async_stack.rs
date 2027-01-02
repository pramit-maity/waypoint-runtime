//! Serial asynchronous cleanup. Promise callbacks own the remaining tasks through GC handles.
use super::*;
use boa_engine::object::builtins::JsPromise;
#[derive(Debug, Trace, Finalize, JsData, Default)]
struct Pending {
    tasks: Vec<Task>,
    error: Option<JsValue>,
}
fn save_failure(p: &JsObject, current: JsValue, c: &mut Context) -> JsResult<()> {
    let old = p
        .downcast_mut::<Pending>()
        .ok_or_else(invalid)?
        .error
        .take();
    let error = if let Some(previous) = old {
        c.suppression_error(current, previous)?.into()
    } else {
        current
    };
    p.downcast_mut::<Pending>().ok_or_else(invalid)?.error = Some(error);
    Ok(())
}
fn advance(p: &JsObject, c: &mut Context) -> JsResult<JsValue> {
    loop {
        let task = p.downcast_mut::<Pending>().ok_or_else(invalid)?.tasks.pop();
        let Some(task) = task else {
            let e = p
                .downcast_mut::<Pending>()
                .ok_or_else(invalid)?
                .error
                .take();
            if let Some(e) = e {
                return Err(JsError::from_opaque(e));
            }
            return Ok(JsValue::undefined());
        };
        let result = match task.call.call(&task.receiver, &task.args, c) {
            Ok(v) => {
                if task.fallback {
                    JsValue::undefined()
                } else {
                    v
                }
            }
            Err(e) => {
                let current = e.into_opaque(c)?;
                save_failure(p, current, c)?;
                continue;
            }
        };
        let next = FunctionObjectBuilder::new(
            c.realm(),
            NativeFunction::from_copy_closure_with_captures(|_, _, p, c| advance(p, c), p.clone()),
        )
        .constructor(false)
        .build();
        let reject = FunctionObjectBuilder::new(
            c.realm(),
            NativeFunction::from_copy_closure_with_captures(
                |_, args, p, c| {
                    save_failure(p, args.first().cloned().unwrap_or_default(), c)?;
                    advance(p, c)
                },
                p.clone(),
            ),
        )
        .constructor(false)
        .build();
        let pending = JsPromise::resolve(result, c)?;
        return Ok(pending.then(Some(next), Some(reject), c)?.into());
    }
}
pub(super) fn dispose_async(this: &JsValue, _: &[JsValue], c: &mut Context) -> JsResult<JsValue> {
    let result = (|| {
        let tasks = take::<true>(&stack::<true>(this, false)?)?;
        let pending = JsObject::from_proto_and_data(None, Pending { tasks, error: None }).upcast();
        advance(&pending, c)
    })();
    match result {
        Ok(v) => Ok(JsPromise::resolve(v, c)?.into()),
        Err(e) => Ok(JsPromise::reject(e, c)?.into()),
    }
}
