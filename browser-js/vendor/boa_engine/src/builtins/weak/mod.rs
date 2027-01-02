//! Boa's implementation of ECMAScript's `WeakRef` object.

mod weak_ref;

pub(crate) use weak_ref::WeakRef;

use crate::{Context, JsData, JsObject, JsValue};
use boa_gc::{Finalize, Trace};

#[derive(Trace, Finalize, JsData, Debug)]
struct Identity(u64);

impl Context {
    // Reuse Boa's ephemeron tables. The internal object never escapes into JS
    // and stores only an id, so it cannot keep its symbol alive.
    pub(crate) fn weak_key(&mut self, value: &JsValue, create: bool) -> Option<JsObject> {
        if let Some(obj) = value.as_object() {
            return Some(obj);
        }
        let sym = value.as_symbol()?;
        let id = sym.hash();
        if let Some((_, obj)) = self.symbol_keys.get(&id) {
            return Some(obj.clone());
        }
        if !create || super::symbol::registered_symbol(&sym) {
            return None;
        }
        let obj = JsObject::from_proto_and_data(None, Identity(id)).upcast();
        self.symbol_keys.insert(id, (sym.downgrade(), obj.clone()));
        Some(obj)
    }

    fn keep_weak_target(&mut self, target: &JsObject) -> JsValue {
        if let Some(key) = target.downcast_ref::<Identity>() {
            let Some(symbol) = self
                .symbol_keys
                .get(&key.0)
                .and_then(|(symbol, _)| symbol.upgrade())
            else {
                return JsValue::undefined();
            };
            self.symbol_roots.push(symbol.clone());
            return symbol.into();
        }
        self.kept_alive.push(target.clone());
        target.clone().into()
    }
}
