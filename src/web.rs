use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use boa_engine::object::builtins::JsArrayBuffer;
/// Copy only the bytes covered by the view, including nonzero offsets.
pub(crate) fn bytes(v: &JsValue, c: &mut Context) -> JsResult<Option<Vec<u8>>> {
    use boa_engine::object::builtins::{JsDataView, JsTypedArray};
    let Some(o) = v.as_object() else {
        return Ok(None);
    };
    let (buffer, off, len) = if let Ok(a) = JsDataView::from_object(o.clone()) {
        (
            a.buffer(c)?,
            a.byte_offset(c)? as usize,
            a.byte_length(c)? as usize,
        )
    } else if let Ok(a) = JsTypedArray::from_object(o.clone()) {
        (a.buffer(c)?, a.byte_offset(c)?, a.byte_length(c)?)
    } else if let Ok(ab) = JsArrayBuffer::from_object(o) {
        return Ok(Some(
            ab.data().ok_or_else(|| typ("Detached buffer"))?.to_vec(),
        ));
    } else {
        return Ok(None);
    };
    let ab = JsArrayBuffer::from_object(obj(&buffer)?)?;
    let data = ab.data().ok_or_else(|| typ("Detached buffer"))?;
    let slice = data
        .get(off..off.saturating_add(len))
        .ok_or_else(|| range("Bad buffer range"))?;
    Ok(Some(slice.to_vec()))
}
pub(crate) fn iterator(v: Vec<JsValue>, c: &mut Context) -> Ret {
    let arr = JsArray::from_iter(v, c);
    arr.get(JsSymbol::iterator(), c)?
        .as_callable()
        .ok_or_else(|| typ("Expected iterator"))?
        .call(&arr.into(), &[], c)
}
#[derive(Debug, Trace, Finalize, JsData)]
#[boa_gc(unsafe_empty_trace)]
struct Codec {
    label: String,
    fatal: bool,
    ignore_bom: bool,
    decoder: Option<encoding_rs::Decoder>,
}
fn codec(name: &'static str, t: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    match name {
        "TextEncoder" | "TextDecoder" => {
            let s = if name == "TextEncoder" || a.get_or_undefined(0).is_undefined() {
                "utf-8".to_owned()
            } else {
                arg(a, 0, c)?
            };
            let enc = encoding_rs::Encoding::for_label_no_replacement(s.as_bytes())
                .ok_or_else(|| range("Unknown encoding"))?;
            let opts = a.get_or_undefined(1);
            let fatal = bool_opt(opts, "fatal", c)?;
            let ignore_bom = bool_opt(opts, "ignoreBOM", c)?;
            Ok(instance(
                name,
                Codec {
                    label: enc.name().to_ascii_lowercase(),
                    fatal,
                    ignore_bom,
                    decoder: None,
                },
                c,
            )
            .into())
        }
        "atob" => {
            required(a, 1)?;
            let mut s = arg(a, 0, c)?;
            s.retain(|ch| !ch.is_ascii_whitespace());
            if s.len().is_multiple_of(4) {
                if s.ends_with("==") {
                    s.truncate(s.len() - 2)
                } else if s.ends_with('=') {
                    s.pop();
                }
            }
            let config = base64::engine::GeneralPurposeConfig::new()
                .with_decode_allow_trailing_bits(true)
                .with_decode_padding_mode(base64::engine::DecodePaddingMode::RequireNone);
            let decoded = base64::engine::GeneralPurpose::new(&base64::alphabet::STANDARD, config)
                .decode(&s)
                .map_err(|_| err("InvalidCharacterError", "Invalid Base64", c))?;
            Ok(js(decoded.into_iter().map(char::from).collect::<String>()))
        }
        "btoa" => {
            required(a, 1)?;
            let bytes = arg(a, 0, c)?
                .chars()
                .map(|ch| {
                    u8::try_from(ch)
                        .map_err(|_| err("InvalidCharacterError", "Expected Latin-1", c))
                })
                .collect::<JsResult<Vec<_>>>()?;
            Ok(js(STANDARD.encode(bytes)))
        }
        _ => {
            let o = obj(t)?;
            let (label, fatal, ignore) = {
                let d = o
                    .downcast_ref::<Codec>()
                    .ok_or_else(|| typ("Invalid text codec"))?;
                (d.label.clone(), d.fatal, d.ignore_bom)
            };
            match name {
                "encoding" => Ok(js(label)),
                "fatal" => Ok(fatal.into()),
                "ignoreBOM" => Ok(ignore.into()),
                "encode" | "encodeInto" => {
                    let source = if a.get_or_undefined(0).is_undefined() {
                        String::new()
                    } else {
                        arg(a, 0, c)?
                    };
                    if name == "encode" {
                        return Ok(JsUint8Array::from_iter(source.bytes(), c)?.into());
                    }
                    let dest = JsUint8Array::from_object(obj(a.get_or_undefined(1))?)?;
                    let cap = dest.length(c)?;
                    let (mut read, mut written) = (0, 0);
                    for ch in source.chars() {
                        if written + ch.len_utf8() > cap {
                            break;
                        }
                        let mut buf = [0; 4];
                        for byte in ch.encode_utf8(&mut buf).bytes() {
                            dest.set(written, byte, true, c)?;
                            written += 1;
                        }
                        read += ch.len_utf16();
                    }
                    let result = JsObject::with_object_proto(c.intrinsics());
                    field(&result, "read", read, c)?;
                    field(&result, "written", written, c)?;
                    Ok(result.into())
                }
                _ => {
                    let stream = bool_opt(a.get_or_undefined(1), "stream", c)?;
                    let buf = if a.get_or_undefined(0).is_undefined() {
                        Vec::new()
                    } else {
                        bytes(&a[0], c)?.ok_or_else(|| typ("Expected a BufferSource"))?
                    };
                    let enc = encoding_rs::Encoding::for_label(label.as_bytes())
                        .ok_or_else(|| range("Invalid encoding"))?;
                    let mut data = o
                        .downcast_mut::<Codec>()
                        .ok_or_else(|| typ("Invalid decoder"))?;
                    let mut decoder = data.decoder.take().unwrap_or_else(|| {
                        if ignore {
                            enc.new_decoder_without_bom_handling()
                        } else {
                            enc.new_decoder_with_bom_removal()
                        }
                    });
                    let cap = decoder
                        .max_utf8_buffer_length(buf.len())
                        .ok_or_else(|| range("Decode size"))?;
                    let mut result = String::with_capacity(cap);
                    let (status, _, bad) = decoder.decode_to_string(&buf, &mut result, !stream);
                    if bad && fatal {
                        return Err(typ("Invalid text data"));
                    }
                    if !matches!(status, encoding_rs::CoderResult::InputEmpty) {
                        return Err(range("Decode output limit"));
                    }
                    if stream {
                        data.decoder = Some(decoder)
                    }
                    Ok(js(result))
                }
            }
        }
    }
}
pub(crate) fn install(c: &mut Context) -> JsResult<()> {
    let w = c.global_object();
    let enc = class("TextEncoder", None, Some((0, codec)), c)?;
    let dec = class("TextDecoder", None, Some((0, codec)), c)?;
    access(&enc, &["encoding"], codec, None, c)?;
    access(&dec, &["encoding", "fatal", "ignoreBOM"], codec, None, c)?;
    methods(&enc, &[("encode", 0), ("encodeInto", 2)], codec, c)?;
    methods(&dec, &[("decode", 0)], codec, c)?;
    methods(&w, &[("atob", 1), ("btoa", 1)], codec, c)
}
