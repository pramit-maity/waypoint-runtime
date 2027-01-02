//! Native conversions for Uint8Array. No injected JavaScript.
use base64::{
    Engine as _, alphabet,
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
};
use boa_engine::{
    Context, JsError, JsNativeError, JsObject, JsResult, JsString, JsValue, NativeFunction,
    js_string,
    native_function::NativeFunctionPointer,
    object::{FunctionObjectBuilder, ObjectInitializer, builtins::JsUint8Array},
    property::{Attribute, PropertyDescriptor},
};
use std::fmt::Write;

pub(crate) fn method(
    object: &JsObject,
    name: &str,
    length: usize,
    func: NativeFunctionPointer,
    c: &mut Context,
) -> JsResult<()> {
    let key = JsString::from(name);
    let f = FunctionObjectBuilder::new(c.realm(), NativeFunction::from_fn_ptr(func))
        .name(key.clone())
        .length(length)
        .constructor(false)
        .build();
    object.define_property_or_throw(
        key,
        PropertyDescriptor::builder()
            .value(f)
            .writable(true)
            .enumerable(false)
            .configurable(true),
        c,
    )?;
    Ok(())
}
fn bad() -> JsError {
    JsNativeError::syntax()
        .with_message("Invalid encoded bytes")
        .into()
}
fn typ(m: &'static str) -> JsError {
    JsNativeError::typ().with_message(m).into()
}
fn target(this: &JsValue) -> JsResult<JsUint8Array> {
    JsUint8Array::from_object(this.as_object().ok_or_else(|| typ("Expected Uint8Array"))?)
}
fn input(args: &[JsValue]) -> JsResult<String> {
    let s = args
        .first()
        .and_then(JsValue::as_string)
        .ok_or_else(|| typ("Expected a string"))?;
    if s.len() > 16 * 1024 * 1024 {
        return Err(JsNativeError::range()
            .with_message("Byte conversion input too large")
            .into());
    }
    s.to_std_string().map_err(|_| bad())
}
fn option(options: Option<&JsValue>, name: &str, c: &mut Context) -> JsResult<JsValue> {
    match options {
        Some(v) if !v.is_undefined() => v
            .as_object()
            .ok_or_else(|| typ("Options must be an object"))?
            .get(JsString::from(name), c),
        _ => Ok(JsValue::undefined()),
    }
}
fn enumeration(
    options: Option<&JsValue>,
    key: &str,
    valid: &[&str],
    c: &mut Context,
) -> JsResult<usize> {
    let v = option(options, key, c)?;
    if v.is_undefined() {
        return Ok(0);
    }
    let val = v
        .as_string()
        .ok_or_else(|| typ("Expected an option string"))?;
    valid
        .iter()
        .position(|s| val == *s)
        .ok_or_else(|| typ("Unsupported conversion option"))
}
fn encode<const HEX: bool>(this: &JsValue, args: &[JsValue], c: &mut Context) -> JsResult<JsValue> {
    let array = target(this)?;
    let options = args.first();
    let url = !HEX && enumeration(options, "alphabet", &["base64", "base64url"], c)? == 1;
    let omit = !HEX && option(options, "omitPadding", c)?.to_boolean();
    array.at(0, c)?;
    if array.length(c)? > 16 * 1024 * 1024 {
        return Err(JsNativeError::range()
            .with_message("Byte conversion input too large")
            .into());
    }
    let bytes = array.iter(c).collect::<Vec<_>>();
    let out = if HEX {
        let mut s = String::with_capacity(bytes.len() * 2);
        for b in bytes {
            write!(s, "{b:02x}").expect("write to string");
        }
        s
    } else {
        let alphabet = if url {
            &alphabet::URL_SAFE
        } else {
            &alphabet::STANDARD
        };
        GeneralPurpose::new(
            alphabet,
            GeneralPurposeConfig::new().with_encode_padding(!omit),
        )
        .encode(&bytes)
    };
    Ok(JsString::from(out.as_str()).into())
}

fn hex(s: &str, max: usize, out: &mut Vec<u8>) -> JsResult<usize> {
    if !s.len().is_multiple_of(2) {
        return Err(bad());
    }
    for pair in s.as_bytes().as_chunks::<2>().0.iter().take(max) {
        let a = (pair[0] as char).to_digit(16).ok_or_else(bad)?;
        let b = (pair[1] as char).to_digit(16).ok_or_else(bad)?;
        out.push((a * 16 + b) as u8);
    }
    Ok(out.len() * 2)
}
fn b64(s: &str, max: usize, url: bool, mode: usize, out: &mut Vec<u8>) -> JsResult<usize> {
    if max == 0 {
        return Ok(0);
    }
    let alphabet = if url {
        &alphabet::URL_SAFE
    } else {
        &alphabet::STANDARD
    };
    let config = GeneralPurposeConfig::new()
        .with_decode_allow_trailing_bits(mode != 1)
        .with_decode_padding_mode(if mode == 1 {
            DecodePaddingMode::RequireCanonical
        } else {
            DecodePaddingMode::Indifferent
        });
    let decoder = GeneralPurpose::new(alphabet, config);
    let mut chunk = [0; 4];
    let mut n = 0;
    let mut read = 0;
    let mut padded = false;
    for (i, b) in s.bytes().enumerate() {
        if matches!(b, b' ' | b'\n' | b'\r' | b'\t' | 12) {
            continue;
        }
        if padded {
            return Err(bad());
        }
        if b != b'=' {
            if (n == 2 && max - out.len() == 1) || (n == 3 && max - out.len() == 2) {
                return Ok(read);
            }
            if !(b.is_ascii_alphanumeric()
                || if url {
                    matches!(b, b'_' | b'-')
                } else {
                    matches!(b, b'+' | b'/')
                })
            {
                return Err(bad());
            }
        } else if n < 2 {
            return Err(bad());
        }
        chunk[n] = b;
        n += 1;
        if n == 4 {
            let mut block = [0; 3];
            let written = decoder.decode_slice(chunk, &mut block).map_err(|_| bad())?;
            if written > max - out.len() {
                return Ok(read);
            }
            out.extend_from_slice(&block[..written]);
            n = 0;
            read = i + 1;
            padded = written < 3;
            if !padded && out.len() == max {
                return Ok(read);
            }
        }
    }
    if n != 0 {
        if mode == 2 {
            return Ok(read);
        }
        if mode == 1 || n == 1 || chunk[..n].contains(&b'=') {
            return Err(bad());
        }
        let bytes = decoder.decode(&chunk[..n]).map_err(|_| bad())?;
        if bytes.len() > max - out.len() {
            return Ok(read);
        }
        out.extend_from_slice(&bytes);
    }
    Ok(s.len())
}

fn decode<const HEX: bool, const SET: bool>(
    this: &JsValue,
    args: &[JsValue],
    c: &mut Context,
) -> JsResult<JsValue> {
    let dest = if SET { Some(target(this)?) } else { None };
    let text = input(args)?;
    let url = !HEX && enumeration(args.get(1), "alphabet", &["base64", "base64url"], c)? == 1;
    let mode = if HEX {
        0
    } else {
        enumeration(
            args.get(1),
            "lastChunkHandling",
            &["loose", "strict", "stop-before-partial"],
            c,
        )?
    };
    let max = if let Some(a) = &dest {
        a.at(0, c)?;
        a.length(c)?
    } else {
        usize::MAX
    };
    let mut out = Vec::new();
    let result = if HEX {
        hex(&text, max, &mut out)
    } else {
        b64(&text, max, url, mode, &mut out)
    };
    if let Some(array) = dest {
        for (i, &b) in out.iter().enumerate() {
            array.set(i as u32, b, true, c)?;
        }
        let read = result?;
        return Ok(ObjectInitializer::new(c)
            .property(js_string!("read"), read as u32, Attribute::all())
            .property(js_string!("written"), out.len() as u32, Attribute::all())
            .build()
            .into());
    }
    result?;
    Ok(JsUint8Array::from_iter(out, c)?.into())
}

pub(crate) fn install(c: &mut Context) -> JsResult<()> {
    let ctor = c
        .global_object()
        .get(js_string!("Uint8Array"), c)?
        .as_object()
        .ok_or_else(|| typ("Missing Uint8Array"))?;
    let proto = ctor
        .get(js_string!("prototype"), c)?
        .as_object()
        .ok_or_else(|| typ("Missing typed array prototype"))?;
    method(&ctor, "fromHex", 1, decode::<true, false>, c)?;
    method(&ctor, "fromBase64", 1, decode::<false, false>, c)?;
    method(&proto, "toHex", 0, encode::<true>, c)?;
    method(&proto, "toBase64", 0, encode::<false>, c)?;
    method(&proto, "setFromHex", 1, decode::<true, true>, c)?;
    method(&proto, "setFromBase64", 1, decode::<false, true>, c)
}
