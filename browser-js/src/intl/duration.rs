use super::*;

const UNITS: [&str; 10] = [
    "year",
    "month",
    "week",
    "day",
    "hour",
    "minute",
    "second",
    "millisecond",
    "microsecond",
    "nanosecond",
];

pub(super) fn configure(settings: &mut Value, opts: &JsObject, c: &mut Context) -> JsResult<()> {
    let style = option(
        opts,
        "style",
        &["long", "short", "narrow", "digital"],
        "short",
        c,
    )?;
    settings["style"] = json!(style);
    let digital = style == "digital";
    let mut numeric_before = false;
    for (i, unit) in UNITS.iter().enumerate() {
        let key = format!("{unit}s");
        let allowed = &["long", "short", "narrow", "numeric", "2-digit"][..if i < 4 {
            3
        } else if i <= 6 {
            5
        } else {
            4
        }];
        let default = if numeric_before || (digital && i >= 4) {
            "numeric"
        } else if digital {
            "short"
        } else {
            &style
        };
        let mut mode = option(opts, &key, allowed, default, c)?;
        let numeric = matches!(mode.as_str(), "numeric" | "2-digit");
        if numeric_before && !numeric {
            return Err(bad("Expected a numeric time field"));
        }
        if numeric_before && (5..=6).contains(&i) {
            mode = "2-digit".to_owned();
        }
        let display = if i <= 6 && numeric { "always" } else { "auto" };
        numeric_before = numeric;
        let show = format!("{key}Display");
        let visibility = option(opts, &show, &["auto", "always"], display, c)?;
        if i > 6 && numeric && visibility == "always" {
            return Err(bad("Fractional units cannot always be displayed"));
        }
        settings[key] = json!(mode);
        settings[show] = json!(visibility);
    }
    let fd = opts.get(js_string!("fractionalDigits"), c)?;
    if !fd.is_undefined() {
        let n = fd.to_number(c)?;
        if !(0.0..=9.0).contains(&n) {
            return Err(bad("Expected 0 to 9 fractional digits"));
        }
        settings["fractionalDigits"] = json!(n as u8);
    }
    Ok(())
}
fn fields(obj: &JsObject, c: &mut Context) -> JsResult<([f64; 10], bool)> {
    let mut values = [0.0; 10];
    let mut sign = 0;
    let mut present = false;
    for i in [3, 4, 8, 7, 5, 1, 9, 6, 2, 0] {
        let v = obj.get(JsString::from(format!("{}s", UNITS[i])), c)?;
        if v.is_undefined() {
            continue;
        }
        let n = v.to_number(c)?;
        if !n.is_finite()
            || n.fract() != 0.0
            || n.abs() > 9_007_199_254_740_991.0
            || (i < 3 && n.abs() >= 4_294_967_296.0)
        {
            return Err(bad("Duration fields must be finite integers within range"));
        }
        if n != 0.0 {
            let direction = if n.is_sign_negative() { -1 } else { 1 };
            if sign != 0 && sign != direction {
                return Err(bad("Duration fields have different signs"));
            }
            sign = direction;
        }
        values[i] = n.abs();
        present = true;
    }
    if !present {
        return Err(typ("A duration must supply at least one field"));
    }
    Ok((values, sign < 0))
}
fn unit_label(parts: &mut Vec<Value>, s: &str, unit: &str) {
    if s.trim().is_empty() {
        literal(parts, s);
        return;
    }
    literal(parts, &s[..s.len() - s.trim_start().len()]);
    parts.push(json!({"type":"unit","unit":unit,"value":s.trim()}));
    literal(parts, &s[s.trim_end().len()..]);
}
impl Config {
    pub(super) fn duration(&self, value: &JsValue, c: &mut Context) -> JsResult<Vec<Value>> {
        let obj = value
            .as_object()
            .ok_or_else(|| typ("Expected a duration object"))?;
        let (values, mut minus) = fields(&obj, c)?;
        let data = self.data();
        let style = self.setting("style");
        let mut chunks: Vec<Vec<Value>> = Vec::new();
        let mut clock = Vec::new();
        let separator = if data["clock"].as_str().is_some_and(|s| s.contains('.')) {
            "."
        } else {
            ":"
        };
        for (i, unit) in UNITS.iter().copied().enumerate() {
            let key = format!("{unit}s");
            let mode = self.setting(&key);
            let digital = matches!(mode, "numeric" | "2-digit");
            let mut n = values[i];
            let mut precision = None;
            let subsec =
                (6..9).contains(&i) && self.setting(&format!("{}s", UNITS[i + 1])) == "numeric";
            if subsec {
                // Accumulate decimal fractions as integers to avoid dropping the last digit.
                let mut ticks = 0u128;
                for v in &values[i + 1..] {
                    ticks = ticks * 1000 + *v as u128;
                }
                let places = 3 * (9 - i);
                let requested = self.options["fractionalDigits"]
                    .as_u64()
                    .map(|v| v as usize);
                let mut digits = requested.unwrap_or(places);
                if requested.is_none() {
                    let mut rest = ticks;
                    while digits > 0 && rest.is_multiple_of(10) {
                        digits -= 1;
                        rest /= 10;
                    }
                }
                let shift = places.saturating_sub(digits);
                n += (ticks / 10u128.pow(shift as u32)) as f64
                    / 10u64.pow((places - shift) as u32) as f64;
                precision = Some(digits);
            }
            let always = self.setting(&format!("{key}Display")) == "always";
            if n != 0.0 || always || (i == 5 && !clock.is_empty() && values[6] != 0.0) {
                let display = if minus { -n } else { n };
                minus = false;
                let number = self.number(
                    display,
                    if mode == "2-digit" { 2 } else { 1 },
                    precision,
                    !digital,
                    c,
                )?;
                if digital {
                    if !clock.is_empty() {
                        literal(&mut clock, separator)
                    }
                    numeric(&mut clock, &number, unit, data);
                } else {
                    let count = self.plural(n, c)?;
                    let rules = &data["units"][mode][unit];
                    let pattern = rules[&count]
                        .as_str()
                        .or(rules["other"].as_str())
                        .or(data["units"]["long"][unit]["other"].as_str())
                        .ok_or_else(|| bad("Missing duration pattern"))?;
                    let mut parts = Vec::new();
                    if let Some((left, right)) = pattern.split_once("{0}") {
                        unit_label(&mut parts, left, unit);
                        numeric(&mut parts, &number, unit, data);
                        unit_label(&mut parts, right, unit);
                    } else {
                        unit_label(&mut parts, pattern, unit);
                    }
                    chunks.push(parts);
                }
            }
            if subsec {
                break;
            }
        }
        if !clock.is_empty() {
            chunks.push(clock)
        }
        if chunks.len() <= 1 {
            return Ok(chunks.pop().unwrap_or_default());
        }
        let labels: Vec<_> = chunks.iter().map(|x| join(x)).collect();
        let opts = json!({"type":"unit","style":if style=="digital"{"short"}else{style}});
        let con = c.intrinsics().constructors().list_format().constructor();
        let fmt = con.construct(
            &[string(self.locale()), JsValue::from_json(&opts, c)?],
            None,
            c,
        )?;
        let parts = invoke(
            &fmt,
            "formatToParts",
            &[JsValue::from_json(&json!(labels), c)?],
            c,
        )?;
        let all = parts.to_json(c)?.ok_or_else(|| typ("Invalid list parts"))?;
        let mut chunks = chunks.into_iter();
        let mut out = Vec::new();
        for part in all.as_array().ok_or_else(|| typ("Expected a list"))? {
            if part["type"] == "element" {
                out.extend(
                    chunks
                        .next()
                        .ok_or_else(|| typ("Unexpected list element"))?,
                );
            } else {
                literal(&mut out, &pick(part, "value"))
            }
        }
        Ok(out)
    }
}
