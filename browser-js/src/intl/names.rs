use super::*;
fn alpha(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|ch| ch.is_ascii_alphabetic())
}
fn named<'a>(map: &'a Value, key: &str, style: &str) -> Option<&'a str> {
    let short = || map.get(format!("{key}-alt-short")).and_then(Value::as_str);
    let full = || map.get(key).and_then(Value::as_str);
    match style {
        "narrow" => map
            .get(format!("{key}-alt-narrow"))
            .and_then(Value::as_str)
            .or_else(short)
            .or_else(full),
        "short" => short().or_else(full),
        _ => full(),
    }
}
impl Config {
    pub(super) fn display_name(&self, value: &JsValue, c: &mut Context) -> JsResult<JsValue> {
        let mut code = text(value, c)?;
        let data = self.data();
        let kind = self.setting("type");
        let style = self.setting("style");
        let mut key = code.clone();
        let invalid = || bad("Invalid display name code");
        match kind {
            "region"
                if alpha(&code, 2)
                    || (code.len() == 3 && code.bytes().all(|b| b.is_ascii_digit())) =>
            {
                code.make_ascii_uppercase()
            }
            "currency" if alpha(&code, 3) => code.make_ascii_uppercase(),
            "script" if alpha(&code, 4) => {
                code.make_ascii_lowercase();
                code[..1].make_ascii_uppercase();
            }
            "language" => {
                if code.split('-').any(|s| s.len() == 1) {
                    return Err(invalid());
                }
                let canon = c.get_data::<Canonical>().ok_or_else(invalid)?.0.clone();
                let obj = canon
                    .call(&JsValue::undefined(), &[string(&code)], c)?
                    .as_object()
                    .ok_or_else(invalid)?;
                code = text(&obj.get(0u32, c)?, c)?;
                if self.setting("languageDisplay") == "dialect"
                    && let Some(name) = named(&data[kind], &code, style)
                {
                    return Ok(string(name));
                }
                let mut tags = code.split('-');
                let language = tags.next().unwrap_or("");
                if let Some(main) = named(&data["language"], language, style) {
                    let mut details = String::new();
                    let pattern = &data["languagePattern"];
                    for tag in tags {
                        let group = if tag.len() == 4 { "script" } else { "region" };
                        let next = named(&data[group], tag, style);
                        if next.is_none() && self.setting("fallback") == "none" {
                            return Ok(JsValue::undefined());
                        }
                        let next = next.unwrap_or(tag);
                        details = if details.is_empty() {
                            next.to_owned()
                        } else {
                            pick(pattern, "localeSeparator")
                                .replace("{0}", &details)
                                .replace("{1}", next)
                        };
                    }
                    return Ok(if details.is_empty() {
                        string(main)
                    } else {
                        string(
                            &pick(pattern, "localePattern")
                                .replace("{0}", main)
                                .replace("{1}", &details),
                        )
                    });
                }
            }
            "calendar"
                if code.split('-').all(|s| {
                    (3..=8).contains(&s.len()) && s.bytes().all(|v| v.is_ascii_alphanumeric())
                }) =>
            {
                code.make_ascii_lowercase();
                key = match code.as_str() {
                    "gregory" => "gregorian",
                    "ethioaa" => "ethiopic-amete-alem",
                    "islamicc" => "islamic-civil",
                    _ => &code,
                }
                .to_owned()
            }
            "dateTimeField" => {
                key = match code.as_str() {
                    "weekOfYear" => "week",
                    "dayPeriod" => "dayperiod",
                    "timeZoneName" => "zone",
                    "era" | "year" | "quarter" | "month" | "weekday" | "day" | "hour"
                    | "minute" | "second" => &code,
                    _ => return Err(invalid()),
                }
                .to_owned()
            }
            _ => return Err(invalid()),
        }
        if !matches!(kind, "calendar" | "dateTimeField") {
            key = code.clone()
        }
        let result = if kind == "currency" {
            data[kind][&key]["name"].as_str()
        } else {
            named(&data[kind], &key, style)
        };
        match result {
            Some(s) => Ok(string(s)),
            None if self.setting("fallback") == "none" => Ok(JsValue::undefined()),
            None => Ok(string(&code)),
        }
    }
}
