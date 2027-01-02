//! Native Intl services. Only immutable configuration is kept on the JS instances.
//! Locale data comes from Unicode CLDR. Number, plural and list rules use ICU4X via Boa.
use boa_engine::{
    Context, JsArgs, JsData, JsError, JsNativeError, JsObject, JsResult, JsString, JsSymbol,
    JsValue, NativeFunction,
    builtins::intl::locale_data,
    class::{Class, ClassBuilder},
    js_string,
    object::builtins::JsArray,
    property::{Attribute, PropertyDescriptor},
};
use boa_gc::{Finalize, Trace};
use serde_json::{Value, json};

mod duration;
mod names;

fn bad(s: impl Into<String>) -> JsError {
    JsNativeError::range().with_message(s.into()).into()
}
fn typ(s: impl Into<String>) -> JsError {
    JsNativeError::typ().with_message(s.into()).into()
}
fn text(v: &JsValue, c: &mut Context) -> JsResult<String> {
    Ok(v.to_string(c)?.to_std_string_escaped())
}
fn string(s: &str) -> JsValue {
    JsString::from(s).into()
}
fn pick(obj: &Value, key: &str) -> String {
    obj[key].as_str().unwrap_or_default().to_owned()
}
fn option(
    o: &JsObject,
    key: &str,
    choices: &[&str],
    default: &str,
    c: &mut Context,
) -> JsResult<String> {
    let v = o.get(JsString::from(key), c)?;
    if v.is_undefined() {
        return Ok(default.to_owned());
    }
    let s = text(&v, c)?;
    if choices.contains(&s.as_str()) {
        Ok(s)
    } else {
        Err(bad(format!("Invalid {key} option")))
    }
}
fn invoke(obj: &JsObject, name: &str, args: &[JsValue], c: &mut Context) -> JsResult<JsValue> {
    obj.get(JsString::from(name), c)?
        .as_callable()
        .ok_or_else(|| typ("Expected an Intl method"))?
        .call(&obj.clone().into(), args, c)
}
fn locales(v: &JsValue, c: &mut Context) -> JsResult<Vec<String>> {
    let canon = c
        .get_data::<Canonical>()
        .ok_or_else(|| typ("Intl realm unavailable"))?
        .0
        .clone();
    let result = canon
        .call(&JsValue::undefined(), std::slice::from_ref(v), c)?
        .as_object()
        .ok_or_else(|| typ("Expected locale list"))?;
    let list = JsArray::from_object(result)?;
    let mut out = Vec::new();
    for i in 0..list.length(c)? {
        let name = text(&list.get(i, c)?, c)?;
        if locale_data::lookup(&name).is_some() {
            out.push(name);
        }
    }
    Ok(out)
}
fn supported(_: &JsValue, a: &[JsValue], c: &mut Context) -> JsResult<JsValue> {
    let names = locales(a.get_or_undefined(0), c)?;
    if !a.get_or_undefined(1).is_undefined() {
        let opts = a[1].to_object(c)?;
        option(
            &opts,
            "localeMatcher",
            &["lookup", "best fit"],
            "best fit",
            c,
        )?;
    }
    JsValue::from_json(&json!(names), c)
}

#[derive(Debug, Clone)]
struct Config {
    options: Value,
}
impl Config {
    fn locale(&self) -> &str {
        self.options["locale"].as_str().unwrap_or("en")
    }
    fn data(&self) -> &'static Value {
        locale_data::data(self.locale())
    }
    fn setting(&self, key: &str) -> &str {
        self.options[key].as_str().unwrap_or("")
    }
    fn new(name: &str, a: &[JsValue], c: &mut Context) -> JsResult<Self> {
        let requested = locales(a.get_or_undefined(0), c)?;
        let locale = requested.first().map_or("en", String::as_str);
        let opts = a.get_or_undefined(1);
        let o = if opts.is_undefined() {
            if name == "DisplayNames" {
                return Err(typ("DisplayNames requires a type"));
            }
            JsObject::with_null_proto()
        } else {
            opts.to_object(c)?
        };
        option(&o, "localeMatcher", &["lookup", "best fit"], "best fit", c)?;
        let mut settings = json!({"locale":locale});
        if name != "DisplayNames" {
            let v = o.get(js_string!("numberingSystem"), c)?;
            let mut nu = locale_data::data(locale)["numbering"]
                .as_str()
                .unwrap_or("latn")
                .to_owned();
            let candidate = if v.is_undefined() {
                locale
                    .split_once("-nu-")
                    .map(|(_, s)| s.split('-').next().unwrap_or("").to_owned())
            } else {
                Some(text(&v, c)?)
            };
            if let Some(sys) = candidate {
                if !sys.split('-').all(|s| {
                    (3..=8).contains(&s.len()) && s.bytes().all(|ch| ch.is_ascii_alphanumeric())
                }) {
                    return Err(bad("Invalid numberingSystem"));
                }
                if matches!(
                    sys.as_str(),
                    "latn"
                        | "beng"
                        | "arab"
                        | "arabext"
                        | "deva"
                        | "thai"
                        | "fullwide"
                        | "gujr"
                        | "knda"
                        | "tamldec"
                        | "telu"
                        | "mlym"
                ) {
                    nu = sys;
                }
            }
            settings["numberingSystem"] = json!(nu);
        }
        if name == "DurationFormat" {
            duration::configure(&mut settings, &o, c)?;
        } else {
            settings["style"] = json!(option(
                &o,
                "style",
                &["long", "short", "narrow"],
                "long",
                c
            )?);
            if name == "DisplayNames" {
                let kind = option(
                    &o,
                    "type",
                    &[
                        "language",
                        "region",
                        "script",
                        "currency",
                        "calendar",
                        "dateTimeField",
                    ],
                    "",
                    c,
                )?;
                if kind.is_empty() {
                    return Err(typ("DisplayNames requires a type"));
                }
                settings["type"] = json!(kind);
                settings["fallback"] = json!(option(&o, "fallback", &["code", "none"], "code", c)?);
                let display = option(
                    &o,
                    "languageDisplay",
                    &["standard", "dialect"],
                    "dialect",
                    c,
                )?;
                if kind == "language" {
                    settings["languageDisplay"] = json!(display);
                }
            } else {
                settings["numeric"] =
                    json!(option(&o, "numeric", &["auto", "always"], "always", c)?);
            }
        }
        Ok(Self { options: settings })
    }
    fn number(
        &self,
        n: f64,
        digits: usize,
        fraction: Option<usize>,
        group: bool,
        c: &mut Context,
    ) -> JsResult<String> {
        let mut opts = json!({"minimumIntegerDigits":digits,"useGrouping":group,"numberingSystem":self.setting("numberingSystem")});
        if let Some(count) = fraction {
            opts["minimumFractionDigits"] = json!(count);
            opts["maximumFractionDigits"] = json!(count);
        }
        let con = c.intrinsics().constructors().number_format().constructor();
        let fmt = con.construct(
            &[string(self.locale()), JsValue::from_json(&opts, c)?],
            None,
            c,
        )?;
        let result = invoke(&fmt, "format", &[n.into()], c)?;
        text(&result, c)
    }
    fn plural(&self, n: f64, c: &mut Context) -> JsResult<String> {
        let ctor = c.intrinsics().constructors().plural_rules().constructor();
        let pr = ctor.construct(&[string(self.locale())], None, c)?;
        let v = invoke(&pr, "select", &[n.abs().into()], c)?;
        text(&v, c)
    }
    fn relative(&self, a: &[JsValue], c: &mut Context) -> JsResult<Vec<Value>> {
        let n = a.get_or_undefined(0).to_number(c)?;
        let raw = text(a.get_or_undefined(1), c)?;
        let unit = raw.strip_suffix('s').unwrap_or(&raw);
        if !n.is_finite()
            || !matches!(
                unit,
                "second" | "minute" | "hour" | "day" | "week" | "month" | "quarter" | "year"
            )
        {
            return Err(bad("Invalid relative time or unit"));
        }
        let style = self.setting("style");
        let key = if style == "long" {
            unit.to_string()
        } else {
            format!("{unit}-{style}")
        };
        let rel = &self.data()["relative"];
        let t = rel.get(&key).unwrap_or(&rel[unit]);
        if self.setting("numeric") == "auto" && n.fract() == 0.0 {
            let key = if n == 0.0 {
                "0".to_owned()
            } else {
                n.to_string()
            };
            if let Some(word) = t["auto"][&key].as_str() {
                return Ok(vec![json!({"type":"literal","value":word})]);
            }
        }
        let count = self.plural(n, c)?;
        let table = &t[if n.is_sign_negative() {
            "past"
        } else {
            "future"
        }];
        let pattern = table[&count]
            .as_str()
            .or(table["other"].as_str())
            .ok_or_else(|| bad("Missing relative time pattern"))?;
        let label = self.number(n.abs(), 1, None, true, c)?;
        let mut parts = vec![];
        if let Some((l, r)) = pattern.split_once("{0}") {
            literal(&mut parts, l);
            numeric(&mut parts, &label, unit, self.data());
            literal(&mut parts, r);
        } else {
            literal(&mut parts, pattern);
        }
        Ok(parts)
    }
}
fn literal(parts: &mut Vec<Value>, s: &str) {
    if !s.is_empty() {
        parts.push(json!({"type":"literal","value":s}))
    }
}
fn numeric(parts: &mut Vec<Value>, s: &str, unit: &str, data: &Value) {
    let mut fraction = false;
    for ch in s.chars() {
        let v = ch.to_string();
        let kind = if ch.is_numeric() {
            if fraction { "fraction" } else { "integer" }
        } else if ch == '-' || ch == '−' {
            "minusSign"
        } else if data["decimal"] == v || ch == '٫' {
            fraction = true;
            "decimal"
        } else if data["group"] == v || ch == '٬' {
            "group"
        } else {
            "literal"
        };
        if let Some(last) = parts.last_mut()
            && last["type"] == kind
            && last["unit"] == unit
        {
            last["value"] = json!(pick(last, "value") + &v);
        } else if kind == "literal" {
            literal(parts, &v);
        } else {
            parts.push(json!({"type":kind,"value":v,"unit":unit}));
        }
    }
}
fn join(parts: &[Value]) -> String {
    parts.iter().filter_map(|v| v["value"].as_str()).collect()
}
fn render(cfg: Config, a: &[JsValue], c: &mut Context, as_parts: bool) -> JsResult<JsValue> {
    if cfg.options.get("type").is_some() {
        return cfg.display_name(a.get_or_undefined(0), c);
    }
    let parts = if cfg.options.get("numeric").is_some() {
        cfg.relative(a, c)?
    } else {
        cfg.duration(a.get_or_undefined(0), c)?
    };
    if as_parts {
        JsValue::from_json(&Value::Array(parts), c)
    } else {
        Ok(string(&join(&parts)))
    }
}

#[derive(Debug, Trace, Finalize, JsData)]
struct Canonical(JsObject);
macro_rules! service {
    ($id:ident,$len:literal,$method:literal) => {
        #[derive(Debug, Trace, Finalize, JsData)]
        // Config owns only serde_json data, with no handles into the GC.
        #[boa_gc(unsafe_empty_trace)]
        struct $id(Config);
        impl $id {
            fn config(v: &JsValue) -> JsResult<Config> {
                let obj = v.as_object().ok_or_else(|| typ("Invalid Intl receiver"))?;
                let instance = obj
                    .downcast_ref::<Self>()
                    .ok_or_else(|| typ("Incompatible Intl receiver"))?;
                Ok(instance.0.clone())
            }
        }
        impl Class for $id {
            const NAME: &'static str = stringify!($id);
            const LENGTH: usize = 0;
            fn data_constructor(_: &JsValue, a: &[JsValue], c: &mut Context) -> JsResult<Self> {
                Ok(Self(Config::new(Self::NAME, a, c)?))
            }
            fn init(b: &mut ClassBuilder<'_>) -> JsResult<()> {
                b.method(
                    js_string!($method),
                    $len,
                    NativeFunction::from_fn_ptr(|v, a, c| render(Self::config(v)?, a, c, false)),
                )
                .method(
                    js_string!("resolvedOptions"),
                    0,
                    NativeFunction::from_fn_ptr(|v, _, c| {
                        JsValue::from_json(&Self::config(v)?.options, c)
                    }),
                )
                .static_method(
                    js_string!("supportedLocalesOf"),
                    1,
                    NativeFunction::from_fn_ptr(supported),
                )
                .property(
                    JsSymbol::to_string_tag(),
                    JsString::from(format!("Intl.{}", Self::NAME)),
                    Attribute::CONFIGURABLE,
                );
                if $method == "format" {
                    b.method(
                        js_string!("formatToParts"),
                        $len,
                        NativeFunction::from_fn_ptr(|v, a, c| render(Self::config(v)?, a, c, true)),
                    );
                }
                Ok(())
            }
        }
    };
}
service!(RelativeTimeFormat, 2, "format");
service!(DurationFormat, 1, "format");
service!(DisplayNames, 1, "of");
fn mount<T: Class>(intl: &JsObject, c: &mut Context) -> JsResult<()> {
    let mut builder = ClassBuilder::new::<T>(c);
    T::init(&mut builder)?;
    let ctor = builder.build().constructor();
    intl.define_property_or_throw(
        JsString::from(T::NAME),
        PropertyDescriptor::builder()
            .value(ctor)
            .writable(true)
            .configurable(true)
            .enumerable(false),
        c,
    )?;
    Ok(())
}
pub(crate) fn install(c: &mut Context) -> JsResult<()> {
    let intl = c
        .global_object()
        .get(js_string!("Intl"), c)?
        .as_object()
        .ok_or_else(|| typ("Expected Intl"))?;
    let canon = intl
        .get(js_string!("getCanonicalLocales"), c)?
        .as_callable()
        .ok_or_else(|| typ("Expected Intl.getCanonicalLocales"))?;
    c.insert_data(Canonical(canon));
    mount::<DisplayNames>(&intl, c)?;
    mount::<RelativeTimeFormat>(&intl, c)?;
    mount::<DurationFormat>(&intl, c)
}
