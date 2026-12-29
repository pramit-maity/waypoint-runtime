//! The network broker owns the origin, cookies, DNS, TLS, redirects and CORS.
//! All wire input is checked again here, even for a request from a renderer.
use reqwest::{
    blocking::{Client, Response},
    cookie::{CookieStore, Jar},
    dns::{Name, Resolve, Resolving},
    header::HeaderMap,
};
use serde::{Deserialize, Serialize};
use std::{
    cell::{Cell, OnceCell},
    collections::BTreeMap,
    io::Read,
    net::{IpAddr, ToSocketAddrs},
    sync::Arc,
    time::Duration,
};
use url::{Host, Url};
use waypoint_js::MAX_SOURCE;
pub type Fields = BTreeMap<String, String>;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Request {
    pub method: String,
    pub headers: Fields,
    #[serde(with = "bytes")]
    pub body: Vec<u8>,
    pub mode: String,
    pub redirect: String,
    pub credentials: String,
    pub cache: String,
}
impl Default for Request {
    fn default() -> Self {
        Self {
            method: "GET".into(),
            headers: Fields::new(),
            body: vec![],
            mode: "cors".into(),
            redirect: "follow".into(),
            credentials: "same-origin".into(),
            cache: "default".into(),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reply {
    pub status: u16,
    pub headers: Fields,
    #[serde(with = "bytes")]
    pub body: Vec<u8>,
    pub url: String,
    pub redirected: bool,
    pub kind: String,
    pub status_text: String,
}
impl Reply {
    pub(crate) fn new(status: u16, mime: String, body: Vec<u8>) -> Self {
        Self {
            status,
            body,
            headers: Fields::from([("content-type".into(), mime)]),
            url: String::new(),
            redirected: false,
            kind: "basic".into(),
            status_text: reqwest::StatusCode::from_u16(status)
                .ok()
                .and_then(|v| v.canonical_reason())
                .unwrap_or("")
                .into(),
        }
    }
    fn opaque(kind: &str) -> Self {
        Self {
            kind: kind.into(),
            status: 0,
            url: String::new(),
            redirected: false,
            headers: Fields::new(),
            body: vec![],
            status_text: String::new(),
        }
    }
}
pub(crate) mod bytes {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use serde::{Deserialize, Deserializer, Serializer, de::Error};
    pub fn serialize<S: Serializer>(v: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&STANDARD.encode(v))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        STANDARD
            .decode(String::deserialize(d)?)
            .map_err(Error::custom)
    }
}
pub type Exchange = std::rc::Rc<dyn Fn(&Url, Request) -> Result<Reply, String>>;
struct PublicResolver;
pub(crate) fn public(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(x) => {
            let [a, b, c, _] = x.octets();
            !(x.is_private()
                || x.is_link_local()
                || x.is_loopback()
                || x.is_documentation()
                || a == 0
                || a >= 224
                || (a == 100 && (64..128).contains(&b))
                || (a == 198 && (18..20).contains(&b))
                || (a == 192 && b == 0 && c == 0)
                || (a == 192 && b == 88 && c == 99))
        }
        IpAddr::V6(x) => {
            let w = x.segments();
            w[0] & 0xe000 == 0x2000
                && w[0] != 0x2002
                && !(w[0] == 0x2001 && (w[1] == 0xdb8 || w[1] < 0x200))
        }
    }
}
impl Resolve for PublicResolver {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let host = name.as_str();
            let list = (host, 0)
                .to_socket_addrs()?
                .filter(move |addr| {
                    if host == "localhost" {
                        addr.ip().is_loopback()
                    } else {
                        public(addr.ip())
                    }
                })
                .collect::<Vec<_>>();
            if list.is_empty() {
                return Err("No permitted address".into());
            }
            Ok(Box::new(list.into_iter()) as reqwest::dns::Addrs)
        })
    }
}
pub fn loopback(u: &Url) -> bool {
    match u.host() {
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        Some(Host::Domain("localhost")) => true,
        _ => false,
    }
}
pub fn validate(base: &Url, url: &Url) -> Result<(), String> {
    if !matches!(url.scheme(), "http" | "https")
        || url.password().is_some()
        || !url.username().is_empty()
        || url.as_str().len() > 65536
    {
        return Err("Invalid web address".into());
    }
    if base.scheme() == "https" && url.scheme() == "http" && !loopback(url) {
        return Err("Mixed content blocked".into());
    }
    if loopback(url) {
        if !loopback(base) || url.host() != base.host() {
            return Err("Loopback address blocked".into());
        }
    } else {
        let allowed = match url.host() {
            Some(Host::Ipv4(ip)) => public(ip.into()),
            Some(Host::Ipv6(ip)) => public(ip.into()),
            Some(Host::Domain(d)) => {
                let d = d.trim_end_matches('.');
                d.contains('.')
                    && ![
                        ".localhost",
                        ".local",
                        ".internal",
                        ".invalid",
                        ".test",
                        ".example",
                        ".onion",
                    ]
                    .iter()
                    .any(|x| d.ends_with(x))
            }
            None => false,
        };
        if !allowed {
            return Err("Restricted address".into());
        }
    }
    if matches!(
        url.port_or_known_default(),
        Some(
            0
            | 1
            | 7
            | 9
            | 11
            | 13
            | 15
            | 17
            | 19
            | 20..=23
            | 25
            | 37
            | 42
            | 43
            | 53
            | 69
            | 77
            | 79
            | 87
            | 95
            | 101..=104
            | 109..=111
            | 113
            | 115
            | 117
            | 119
            | 123
            | 135
            | 137
            | 139
            | 143
            | 161
            | 179
            | 389
            | 427
            | 465
            | 512..=515
            | 526
            | 530..=532
            | 540
            | 548
            | 554
            | 556
            | 563
            | 587
            | 601
            | 636
            | 989
            | 990
            | 993
            | 995
            | 1719
            | 1720
            | 1723
            | 2049
            | 3659
            | 4045
            | 5060
            | 5061
            | 6000
            | 6566
            | 6665..=6669
            | 6679
            | 6697
            | 10080,
        )
    ) {
        return Err("Blocked port".into());
    }
    Ok(())
}
fn forbidden(k: &str) -> bool {
    matches!(
        k,
        "host"
            | "cookie"
            | "cookie2"
            | "content-length"
            | "origin"
            | "referer"
            | "connection"
            | "upgrade"
            | "transfer-encoding"
            | "expect"
            | "te"
            | "trailer"
            | "accept-encoding"
            | "via"
            | "keep-alive"
            | "accept-charset"
            | "date"
            | "dnt"
            | "user-agent"
            | "x-http-method"
            | "x-method-override"
            | "x-http-method-override"
    ) || ["sec-", "proxy-", "access-control-request-"]
        .iter()
        .any(|s| k.starts_with(s))
}
fn simple(k: &str, v: &str) -> bool {
    if v.len() > 128 {
        return false;
    }
    match k {
        "accept-language" | "content-language" => v
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" *,-.;=".contains(&b)),
        "accept" | "content-type" => {
            !v.bytes()
                .any(|b| b < 32 && b != 9 || b == 127 || b"\"():<>?@[\\]{}".contains(&b))
                && (k == "accept"
                    || matches!(
                        v.split(';')
                            .next()
                            .unwrap_or("")
                            .trim()
                            .to_ascii_lowercase()
                            .as_str(),
                        "application/x-www-form-urlencoded" | "multipart/form-data" | "text/plain"
                    ))
        }
        _ => false,
    }
}
fn field<'a>(h: &'a HeaderMap, k: &str) -> &'a str {
    h.get(k).and_then(|v| v.to_str().ok()).unwrap_or("")
}
fn cors(h: &HeaderMap, origin: &str, credentials: bool) -> Result<(), String> {
    let allowed = field(h, "access-control-allow-origin");
    if h.get_all("access-control-allow-origin").iter().count() != 1
        || !(allowed == origin || allowed == "*" && !credentials)
        || credentials && field(h, "access-control-allow-credentials") != "true"
    {
        Err("CORS origin check failed".into())
    } else {
        Ok(())
    }
}
fn list_has(h: &HeaderMap, k: &str, value: &str, wild: bool) -> bool {
    h.get_all(k)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|s| s.split(','))
        .any(|s| s.trim().eq_ignore_ascii_case(value) || wild && s.trim() == "*")
}
fn response_headers(h: &HeaderMap, filtered: bool, credentials: bool) -> Fields {
    let mut out = Fields::new();
    for (k, v) in h {
        let name = k.as_str();
        if matches!(name, "set-cookie" | "set-cookie2")
            || filtered
                && !matches!(
                    name,
                    "cache-control"
                        | "content-language"
                        | "content-length"
                        | "content-type"
                        | "expires"
                        | "last-modified"
                        | "pragma"
                )
                && !list_has(h, "access-control-expose-headers", name, !credentials)
        {
            continue;
        }
        if let Ok(v) = v.to_str() {
            out.entry(name.into())
                .and_modify(|s| {
                    s.push_str(", ");
                    s.push_str(v)
                })
                .or_insert_with(|| v.into());
        }
    }
    out
}
pub struct Network {
    base: Url,
    client: OnceCell<Result<Client, String>>,
    cookies: Jar,
    count: Cell<usize>,
    cookie_bytes: Cell<usize>,
    #[cfg(test)]
    pub(crate) root: Option<Vec<u8>>,
}
impl Network {
    pub fn new(base: Url) -> Self {
        Self {
            base,
            client: OnceCell::new(),
            cookies: Jar::default(),
            count: Cell::new(0),
            cookie_bytes: Cell::new(0),
            #[cfg(test)]
            root: None,
        }
    }
    pub fn transport(self) -> Exchange {
        std::rc::Rc::new(move |url, req| self.exchange(url, req))
    }
    fn client(&self) -> Result<&Client, String> {
        self.client
            .get_or_init(|| {
                let mut roots = rustls::RootCertStore::empty();
                roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
                #[cfg(test)]
                if let Some(cert) = &self.root {
                    roots
                        .add(rustls::pki_types::CertificateDer::from(cert.clone()))
                        .map_err(|e| e.to_string())?
                }
                let mut config = rustls::ClientConfig::builder_with_provider(Arc::new(
                    rustls_rustcrypto::provider(),
                ))
                .with_safe_default_protocol_versions()
                .map_err(|e| e.to_string())?
                .with_root_certificates(roots)
                .with_no_client_auth();
                config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
                Client::builder()
                    .use_preconfigured_tls(config)
                    .no_proxy()
                    .redirect(reqwest::redirect::Policy::none())
                    .timeout(Duration::from_secs(10))
                    .connect_timeout(Duration::from_secs(6))
                    .dns_resolver(Arc::new(PublicResolver))
                    .user_agent("Waypoint/0.5.0")
                    .build()
                    .map_err(|e| e.to_string())
            })
            .as_ref()
            .map_err(Clone::clone)
    }
    pub fn open(&mut self) -> Result<Reply, String> {
        let res = self.run(self.base.clone(), Request::default(), true)?;
        if !(200..300).contains(&res.status) {
            return Err(format!("Page returned HTTP {}", res.status));
        }
        self.base = Url::parse(&res.url).map_err(|e| e.to_string())?;
        Ok(res)
    }
    pub fn exchange(&self, url: &Url, req: Request) -> Result<Reply, String> {
        self.run(url.clone(), req, false)
    }
    fn run(&self, mut url: Url, mut req: Request, navigate: bool) -> Result<Reply, String> {
        if req.body.len() > MAX_SOURCE
            || req.headers.len() > 128
            || req
                .headers
                .iter()
                .map(|(k, v)| k.len() + v.len())
                .sum::<usize>()
                > 32768
            || !matches!(
                req.method.as_str(),
                "GET" | "POST" | "HEAD" | "PUT" | "DELETE" | "OPTIONS" | "PATCH"
            )
            || !matches!(req.mode.as_str(), "same-origin" | "cors" | "no-cors")
            || !matches!(req.redirect.as_str(), "manual" | "error" | "follow")
            || !matches!(req.credentials.as_str(), "omit" | "same-origin" | "include")
        {
            return Err("Invalid request options".into());
        }
        req.headers
            .retain(|k, _| k == &k.to_ascii_lowercase() && !forbidden(k));
        let origin = self.base.origin().ascii_serialization();
        let cred = req.credentials == "include";
        let mut tainted = false;
        for hop in 0..=20 {
            url.set_fragment(None);
            validate(&self.base, &url)?;
            if self.count.get() >= 512 {
                return Err("Network budget exceeded".into());
            }
            self.count.set(self.count.get() + 1);
            let cross = url.origin() != self.base.origin();
            tainted |= cross;
            if cross && req.mode == "same-origin" {
                return Err("Cross-origin request denied".into());
            }
            let cors_request = !navigate && req.mode == "cors" && tainted;
            let needs_method = !matches!(req.method.as_str(), "GET" | "HEAD" | "POST");
            let names = req
                .headers
                .iter()
                .filter(|(k, v)| !simple(k, v))
                .map(|(k, _)| k.as_str())
                .collect::<Vec<_>>();
            if req.mode == "no-cors" && (needs_method || !names.is_empty()) {
                return Err("Invalid no-cors request".into());
            }
            if cors_request && (needs_method || !names.is_empty()) {
                let mut pre = self
                    .client()?
                    .request(reqwest::Method::OPTIONS, url.clone())
                    .header("origin", &origin)
                    .header("access-control-request-method", &req.method);
                if !names.is_empty() {
                    pre = pre.header("access-control-request-headers", names.join(","))
                }
                let response = pre.send().map_err(|_| "Preflight request failed")?;
                let headers = response.headers();
                cors(headers, &origin, cred)?;
                if !response.status().is_success()
                    || needs_method
                        && !list_has(headers, "access-control-allow-methods", &req.method, !cred)
                    || names.iter().any(|k| {
                        !list_has(
                            headers,
                            "access-control-allow-headers",
                            k,
                            !cred && *k != "authorization",
                        )
                    })
                {
                    return Err("CORS preflight denied".into());
                }
            }
            let method =
                reqwest::Method::from_bytes(req.method.as_bytes()).map_err(|_| "Invalid method")?;
            let mut builder = self.client()?.request(method, url.clone());
            for (name, v) in &req.headers {
                builder = builder.header(name, v)
            }
            if cors_request || !matches!(req.method.as_str(), "GET" | "HEAD") {
                builder = builder.header("origin", &origin)
            }
            if matches!(req.cache.as_str(), "no-store" | "reload" | "no-cache") {
                builder = builder.header("cache-control", "no-cache")
            }
            let use_cookies = !cross && req.credentials != "omit" && !tainted;
            if use_cookies && let Some(cookies) = self.cookies.cookies(&url) {
                builder = builder.header("cookie", cookies)
            }
            if !req.body.is_empty() || matches!(req.method.as_str(), "POST" | "PUT" | "PATCH") {
                builder = builder.body(req.body.clone())
            }
            let response = builder.send().map_err(|e| {
                if e.is_timeout() {
                    "Network timeout"
                } else {
                    "HTTP or TLS request failed"
                }
            })?;
            let headers = response.headers();
            if cors_request {
                cors(headers, &origin, cred)?
            }
            if use_cookies {
                for value in headers
                    .get_all("set-cookie")
                    .iter()
                    .filter_map(|s| s.to_str().ok())
                {
                    if value.len() <= 4096
                        && self.cookie_bytes.get() + value.len() <= 262144
                        && !value.split(';').skip(1).any(|kv| {
                            kv.split_once('=')
                                .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("domain"))
                        })
                    {
                        self.cookie_bytes.set(self.cookie_bytes.get() + value.len());
                        self.cookies.add_cookie_str(value, &url);
                    }
                }
            }
            let status = response.status().as_u16();
            if matches!(status, 301 | 302 | 303 | 307 | 308)
                && let Some(loc) = headers.get("location")
            {
                match req.redirect.as_str() {
                    "manual" => return Ok(Reply::opaque("opaqueredirect")),
                    "error" => return Err("Redirect denied".into()),
                    _ => {}
                }
                let next = url
                    .join(loc.to_str().map_err(|_| "Invalid location")?)
                    .map_err(|_| "Bad redirect URL")?;
                if next.origin() != url.origin() {
                    req.headers.remove("authorization");
                    if !navigate && cross {
                        return Err("Multi-origin redirect denied".into());
                    }
                }
                if (status == 303 && req.method != "HEAD")
                    || (matches!(status, 301 | 302) && req.method == "POST")
                {
                    req.method = "GET".into();
                    req.body.clear();
                    req.headers.retain(|k, _| !k.starts_with("content-"))
                }
                url = next;
                continue;
            }
            if tainted && req.mode == "no-cors" {
                return Ok(Reply::opaque("opaque"));
            }
            return Self::finish(response, &url, hop > 0, cors_request, cred);
        }
        Err("Redirect limit exceeded".into())
    }
    fn finish(
        response: Response,
        url: &Url,
        redirected: bool,
        filtered: bool,
        cred: bool,
    ) -> Result<Reply, String> {
        let status = response.status();
        let headers = response_headers(response.headers(), filtered, cred);
        let mut body = vec![];
        response
            .take((MAX_SOURCE + 1) as u64)
            .read_to_end(&mut body)
            .map_err(|_| "Response read failed")?;
        if body.len() > MAX_SOURCE {
            return Err("Decoded response exceeds 4 MiB".into());
        }
        Ok(Reply {
            status: status.as_u16(),
            headers,
            body,
            url: url.to_string(),
            redirected,
            kind: if filtered { "cors" } else { "basic" }.into(),
            status_text: status.canonical_reason().unwrap_or("").into(),
        })
    }
}
