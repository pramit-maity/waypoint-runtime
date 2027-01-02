//! CLDR currency decoration around the same rounded ICU decimal as NumberFormat.
use super::super::locale_data;
use super::{
    Context, CurrencyDisplay, CurrencySign, Decimal, JsResult, JsValue, NumberFormat,
    UnitFormatOptions, to_intl_mathematical_value, unwrap_number_format,
};
use crate::JsArgs;
use serde_json::{Value, json};
use writeable::Writeable;

type Parts = Vec<(&'static str, String)>;
fn push(parts: &mut Parts, kind: &'static str, text: &str) {
    if text.is_empty() {
        return;
    }
    if let Some((old, s)) = parts.last_mut()
        && *old == kind
    {
        s.push_str(text);
        return;
    }
    parts.push((kind, text.to_owned()));
}
fn digits(parts: &mut Parts, number: &str, d: &Value) {
    let mut fraction = false;
    for ch in number.chars() {
        let mut bytes = [0; 4];
        let s: &str = ch.encode_utf8(&mut bytes);
        let kind = if ch.is_numeric() {
            if fraction { "fraction" } else { "integer" }
        } else if d["decimal"] == s || s == "٫" {
            fraction = true;
            "decimal"
        } else if d["group"] == s || s == "٬" {
            "group"
        } else {
            match ch {
                '-' | '−' => "minusSign",
                '+' => "plusSign",
                _ => "literal",
            }
        };
        push(parts, kind, s);
    }
}
impl NumberFormat {
    fn decorated(&self, x: &mut Decimal) -> Parts {
        let raw = self.format(x).write_to_string().into_owned();
        let locale = self.locale.to_string();
        let d = locale_data::data(&locale);
        let mut parts = vec![];
        let UnitFormatOptions::Currency {
            currency,
            display,
            sign,
        } = &self.unit_options
        else {
            digits(&mut parts, &raw, d);
            return parts;
        };
        let code = currency.to_js_string().to_std_string_escaped();
        let data = &d["currency"][code.as_str()];
        let name = matches!(display, CurrencyDisplay::Name);
        let category = if x.to_string().trim_start_matches('-') == "1" {
            "one"
        } else {
            "other"
        };
        let label = match display {
            CurrencyDisplay::Symbol => data["sym"].as_str(),
            CurrencyDisplay::NarrowSymbol => data["narrow"].as_str(),
            CurrencyDisplay::Code => None,
            CurrencyDisplay::Name => data[category]
                .as_str()
                .or(data["other"].as_str())
                .or(data["name"].as_str()),
        }
        .unwrap_or(&code);
        let accounting = matches!(sign, CurrencySign::Accounting);
        let pattern = if name {
            d["moneyNames"][category]
                .as_str()
                .or(d["moneyNames"]["other"].as_str())
                .unwrap_or("{0} {1}")
                .replace("{0}", "#")
                .replace("{1}", "¤")
        } else {
            d[if accounting { "accounting" } else { "standard" }]
                .as_str()
                .unwrap_or("¤#")
                .to_owned()
        };
        let (positive, negative) = pattern
            .split_once(';')
            .map_or((pattern.as_str(), None), |(p, n)| (p, Some(n)));
        let negative_value = raw.contains(['-', '−']);
        let format = if negative_value {
            negative.unwrap_or(positive)
        } else {
            positive
        };
        let first = raw.find(char::is_numeric).unwrap_or(0);
        let (prefix, number) = raw.split_at(first);
        if !negative_value || negative.is_none() {
            digits(&mut parts, prefix, d);
        }
        let mut rendered = false;
        let mut currency_before = false;
        let mut after_digits = false;
        for ch in format.chars() {
            match ch {
                '#' | '0' | ',' | '.' => {
                    if !rendered {
                        if currency_before && label.ends_with(char::is_alphabetic) {
                            push(&mut parts, "literal", "\u{a0}");
                        }
                        digits(&mut parts, number, d);
                        rendered = true;
                        after_digits = true;
                    }
                }
                '¤' => {
                    if after_digits && label.starts_with(char::is_alphabetic) {
                        push(&mut parts, "literal", "\u{a0}");
                    }
                    push(&mut parts, "currency", label);
                    currency_before = true;
                }
                '-' => digits(&mut parts, prefix, d),
                c => {
                    push(&mut parts, "literal", &c.to_string());
                    currency_before = false;
                    after_digits = false;
                }
            }
        }
        parts
    }
    pub(crate) fn render_number(&self, x: &mut Decimal) -> String {
        if !matches!(self.unit_options, UnitFormatOptions::Currency { .. }) {
            return self.format(x).write_to_string().into_owned();
        }
        self.decorated(x).into_iter().map(|(_, s)| s).collect()
    }
    pub(super) fn format_to_parts(
        this: &JsValue,
        args: &[JsValue],
        c: &mut Context,
    ) -> JsResult<JsValue> {
        let nf = unwrap_number_format(this, c)?;
        let mut x = to_intl_mathematical_value(args.get_or_undefined(0), c)?;
        let parts = nf.borrow().data().decorated(&mut x);
        let array = parts
            .into_iter()
            .map(|(k, v)| json!({"type":k,"value":v}))
            .collect();
        JsValue::from_json(&Value::Array(array), c)
    }
}
