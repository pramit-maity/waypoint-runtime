//! Internal, per-activation resource lists. No dependency on mutable JS globals.
use super::{IndexOperand, Operation, RegisterOperand as Reg};
use crate::{Context, JsData, JsNativeError, JsObject, JsResult, JsSymbol, JsValue};
use boa_gc::{Finalize, Trace};

#[derive(Debug, Trace, Finalize, JsData, Default)]
struct Resources(Vec<Resource>);
#[derive(Debug, Trace, Finalize)]
struct Resource {
    receiver: JsValue,
    callback: Option<JsObject>,
    asynchronous: bool,
    fallback: bool,
}
macro_rules! resource_op {
    ($op:ident) => {
        #[derive(Clone, Copy, Debug)]
        pub(crate) struct $op;
        impl Operation for $op {
            const NAME: &'static str = stringify!($op);
            const INSTRUCTION: &'static str = concat!("INST - ", stringify!($op));
            const COST: u8 = 8;
        }
    };
}
resource_op!(ResourceAdd);
resource_op!(ResourcePop);
resource_op!(ResourceFailure);

impl ResourceAdd {
    pub(crate) fn operation(
        (stack, src, hint): (Reg, Reg, IndexOperand),
        c: &mut Context,
    ) -> JsResult<()> {
        let receiver = c.vm.get_register(src.into()).clone();
        let asynchronous = u32::from(hint) != 0;
        let mut fallback = false;
        let callback = if receiver.is_null_or_undefined() {
            if !asynchronous {
                return Ok(());
            }
            None
        } else {
            let obj = receiver
                .as_object()
                .ok_or_else(|| JsNativeError::typ().with_message("Expected a disposable object"))?;
            let mut method = if asynchronous {
                obj.get(JsSymbol::async_dispose(), c)?
            } else {
                JsValue::undefined()
            };
            if method.is_null_or_undefined() {
                fallback = asynchronous;
                method = obj.get(JsSymbol::dispose(), c)?;
            }
            Some(method.as_callable().ok_or_else(|| {
                JsNativeError::typ().with_message("Missing callable dispose method")
            })?)
        };
        let list = if let Some(list) = c.vm.get_register(stack.into()).as_object() {
            list
        } else {
            let list = JsObject::from_proto_and_data(None, Resources::default()).upcast();
            c.vm.set_register(stack.into(), list.clone().into());
            list
        };
        list.downcast_mut::<Resources>()
            .ok_or_else(|| JsNativeError::typ().with_message("Invalid disposal frame"))?
            .0
            .push(Resource {
                receiver,
                callback,
                asynchronous,
                fallback,
            });
        Ok(())
    }
}
impl ResourcePop {
    pub(crate) fn operation(
        (stack, result, done, wait): (Reg, Reg, Reg, Reg),
        c: &mut Context,
    ) -> JsResult<()> {
        let item =
            c.vm.get_register(stack.into())
                .as_object()
                .and_then(|o| o.downcast_mut::<Resources>()?.0.pop());
        c.vm.set_register(done.into(), item.is_none().into());
        if let Some(item) = item {
            // Pop before calling user code. No RefCell borrow spans the callback.
            let value = match &item.callback {
                Some(call) => call.call(&item.receiver, &[], c)?,
                None => JsValue::undefined(),
            };
            c.vm.set_register(wait.into(), item.asynchronous.into());
            c.vm.set_register(
                result.into(),
                if item.fallback {
                    JsValue::undefined()
                } else {
                    value
                },
            );
        }
        Ok(())
    }
}
impl ResourceFailure {
    pub(crate) fn operation(
        (error, current, failed): (Reg, Reg, Reg),
        c: &mut Context,
    ) -> JsResult<()> {
        let current = c.vm.get_register(current.into()).clone();
        let value = if c.vm.get_register(failed.into()).to_boolean() {
            let previous = c.vm.get_register(error.into()).clone();
            let obj = c.suppression_error(current, previous)?;
            obj.into()
        } else {
            current
        };
        c.vm.set_register(error.into(), value);
        c.vm.set_register(failed.into(), true.into());
        Ok(())
    }
}
