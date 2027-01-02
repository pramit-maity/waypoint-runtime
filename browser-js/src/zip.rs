//! Lazy synchronous Iterator.zip, with close propagation and uneven-input modes.
use crate::bytes::method;
use boa_engine::{
    Context, JsData, JsNativeError, JsObject, JsResult, JsSymbol, JsValue,
    builtins::iterable::create_iter_result_object, js_string, object::builtins::JsArray,
};
use boa_gc::{Finalize, Trace};
fn invalid() -> boa_engine::JsError {
    JsNativeError::typ()
        .with_message("Invalid iterator or iterator result")
        .into()
}

#[derive(Trace, Finalize, Debug)]
struct Cursor {
    obj: JsObject,
    next: JsObject,
    done: bool,
}
impl Cursor {
    fn open(v: &JsValue, allow_direct: bool, c: &mut Context) -> JsResult<Self> {
        let input = v.as_object().ok_or_else(invalid)?;
        let iter = input.get(JsSymbol::iterator(), c)?;
        let obj = if allow_direct && iter.is_null_or_undefined() {
            input
        } else {
            iter.as_callable()
                .ok_or_else(invalid)?
                .call(v, &[], c)?
                .as_object()
                .ok_or_else(invalid)?
        };
        let next = obj
            .get(js_string!("next"), c)?
            .as_callable()
            .ok_or_else(invalid)?;
        Ok(Self {
            obj,
            next,
            done: false,
        })
    }
    fn step(&mut self, c: &mut Context) -> JsResult<Option<JsValue>> {
        if self.done {
            return Ok(None);
        }
        self.done = true;
        let r = self
            .next
            .call(&self.obj.clone().into(), &[], c)?
            .as_object()
            .ok_or_else(invalid)?;
        if r.get(js_string!("done"), c)?.to_boolean() {
            return Ok(None);
        }
        let v = r.get(js_string!("value"), c)?;
        self.done = false;
        Ok(Some(v))
    }
    fn close(&mut self, c: &mut Context) -> JsResult<()> {
        if self.done {
            return Ok(());
        }
        self.done = true;
        let ret = self.obj.get(js_string!("return"), c)?;
        if !ret.is_null_or_undefined() {
            ret.as_callable()
                .ok_or_else(invalid)?
                .call(&self.obj.clone().into(), &[], c)?
                .as_object()
                .ok_or_else(invalid)?;
        }
        Ok(())
    }
}
#[derive(Trace, Finalize, Debug)]
struct Rows {
    streams: Vec<Cursor>,
    padding: Vec<JsValue>,
    mode: u8,
}
impl Rows {
    fn close(&mut self, c: &mut Context) -> JsResult<()> {
        let mut result = Ok(());
        for stream in self.streams.iter_mut().rev() {
            let r = stream.close(c);
            if result.is_ok() {
                result = r;
            }
        }
        result
    }
    fn next(&mut self, c: &mut Context) -> JsResult<Option<JsValue>> {
        let mut values = Vec::new();
        let mut finished = 0;
        for (i, stream) in self.streams.iter_mut().enumerate() {
            match stream.step(c)? {
                Some(v) => values.push(v),
                None if self.mode == 0 => return Ok(None),
                None => {
                    finished += 1;
                    values.push(self.padding.get(i).cloned().unwrap_or_default());
                }
            }
            if self.mode == 2 && finished > 0 && finished <= i {
                return Err(JsNativeError::typ()
                    .with_message("Iterator.zip inputs have unequal lengths")
                    .into());
            }
        }
        if finished == self.streams.len() {
            return Ok(None);
        }
        Ok(Some(JsArray::from_iter(values, c).into()))
    }
}

#[derive(Trace, Finalize, Debug, JsData)]
struct Zip {
    rows: Option<Rows>,
    done: bool,
}

fn advance<const CLOSE: bool>(this: &JsValue, _: &[JsValue], c: &mut Context) -> JsResult<JsValue> {
    let obj = this.as_object().ok_or_else(invalid)?;
    let mut rows = {
        let mut z = obj.downcast_mut::<Zip>().ok_or_else(invalid)?;
        if z.done {
            return Ok(create_iter_result_object(JsValue::undefined(), true, c));
        }
        z.rows
            .take()
            .ok_or_else(|| JsNativeError::typ().with_message("Iterator is already running"))?
    };
    // No borrow of the iterator is held across calls into page code.
    let result = if CLOSE { Ok(None) } else { rows.next(c) };
    if let Ok(Some(row)) = result {
        obj.downcast_mut::<Zip>().ok_or_else(invalid)?.rows = Some(rows);
        return Ok(create_iter_result_object(row, false, c));
    }
    obj.downcast_mut::<Zip>().ok_or_else(invalid)?.done = true;
    let closing = rows.close(c);
    result?;
    closing?;
    Ok(create_iter_result_object(JsValue::undefined(), true, c))
}

fn zip(_: &JsValue, args: &[JsValue], c: &mut Context) -> JsResult<JsValue> {
    let input = args.first().ok_or_else(invalid)?;
    let mut mode = 0;
    let mut padding = JsValue::undefined();
    if let Some(v) = args.get(1).filter(|v| !v.is_undefined()) {
        let options = v.as_object().ok_or_else(invalid)?;
        let val = options.get(js_string!("mode"), c)?;
        if !val.is_undefined() {
            let name = val.as_string().ok_or_else(invalid)?;
            mode = match name.to_std_string_escaped().as_str() {
                "shortest" => 0,
                "longest" => 1,
                "strict" => 2,
                _ => return Err(JsNativeError::typ().with_message("Invalid zip mode").into()),
            };
        }
        if mode == 1 {
            padding = options.get(js_string!("padding"), c)?;
        }
    }
    let mut rows = Rows {
        streams: vec![],
        padding: vec![],
        mode,
    };
    let mut outer = Cursor::open(input, false, c)?;
    let setup = (|| -> JsResult<()> {
        while let Some(value) = outer.step(c)? {
            if rows.streams.len() >= 4096 {
                return Err(JsNativeError::range()
                    .with_message("Too many input iterators")
                    .into());
            }
            rows.streams.push(Cursor::open(&value, true, c)?);
        }
        if !padding.is_undefined() {
            let mut pad = Cursor::open(&padding, false, c)?;
            for _ in 0..rows.streams.len() {
                let Some(v) = pad.step(c)? else {
                    break;
                };
                rows.padding.push(v);
            }
            pad.close(c)?;
        }
        Ok(())
    })();
    if let Err(e) = setup {
        let _ = outer.close(c);
        let _ = rows.close(c);
        return Err(e);
    }
    let proto = c.intrinsics().constructors().iterator().prototype();
    let o = JsObject::from_proto_and_data(
        proto,
        Zip {
            rows: Some(rows),
            done: false,
        },
    )
    .upcast();
    method(&o, "next", 0, advance::<false>, c)?;
    method(&o, "return", 0, advance::<true>, c)?;
    Ok(o.into())
}
pub(crate) fn install(c: &mut Context) -> JsResult<()> {
    let ctor = c.intrinsics().constructors().iterator().constructor();
    method(&ctor, "zip", 1, zip, c)
}
