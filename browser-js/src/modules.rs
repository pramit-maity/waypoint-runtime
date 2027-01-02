//! One URL-indexed module cache per document. Only the CLI opts into disk access.
use crate::MAX_SOURCE;
use boa_engine::{
    Context, JsNativeError, JsObject, JsResult, JsString, Module, Source, js_string,
    module::{ModuleLoader, ModuleRequest, Referrer},
};
use std::{
    cell::RefCell,
    collections::HashMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    rc::Rc,
};
use url::Url;

const MAX_MODULES: usize = 128;
const MAX_BUNDLE: usize = 16 * 1024 * 1024;

type Provider = Rc<dyn Fn(&Url, bool) -> Result<String, String>>;
pub(crate) struct Loader {
    pub(crate) provider: RefCell<Option<Provider>>,
    base: Url,
    root: Option<PathBuf>,
    texts: RefCell<HashMap<Url, Rc<str>>>,
    parsed: RefCell<HashMap<Url, Module>>,
}

fn failure(message: impl Into<String>) -> boa_engine::JsError {
    JsNativeError::typ().with_message(message.into()).into()
}

/// Reads one regular UTF-8 source file, including a possible BOM.
pub fn read_source(path: &Path) -> Result<String, String> {
    if !path.is_file() {
        return Err(format!("Expected a regular file at {}", path.display()));
    }
    let mut text = String::new();
    fs::File::open(path)
        .and_then(|file| file.take(MAX_SOURCE as u64 + 1).read_to_string(&mut text))
        .map_err(|e| format!("{} • {e}", path.display()))?;
    if text.len() > MAX_SOURCE {
        return Err("Source exceeds 4 MiB".into());
    }
    Ok(text)
}

impl Loader {
    pub(crate) fn new(base: Url, root: Option<PathBuf>) -> Self {
        Self {
            base,
            root,
            texts: RefCell::new(HashMap::new()),
            parsed: RefCell::new(HashMap::new()),
            provider: RefCell::default(),
        }
    }
    pub(crate) fn add(&self, url: Url, text: &str) -> Result<(), String> {
        let mut texts = self.texts.borrow_mut();
        if texts.contains_key(&url) {
            return Err(format!("Source already registered for {url}"));
        }
        if text.len() > MAX_SOURCE {
            return Err("Source exceeds 4 MiB".into());
        }
        if texts.len() >= MAX_MODULES
            || texts.values().map(|s| s.len()).sum::<usize>() + text.len() > MAX_BUNDLE
        {
            return Err("Module bundle limit reached".into());
        }
        texts.insert(url, text.into());
        Ok(())
    }
    fn text(&self, url: &Url) -> JsResult<Rc<str>> {
        if let Some(t) = self.texts.borrow().get(url) {
            return Ok(t.clone());
        }
        let Some(root) = &self.root else {
            return Err(failure(format!("No module registered for {url}")));
        };
        if url.scheme() != "file" || url.host().is_some() || url.path().starts_with("//") {
            return Err(failure("Only local file imports are enabled"));
        }
        let path = url
            .to_file_path()
            .map_err(|_| failure("Invalid file URL"))?;
        if path.components().any(|part|matches!(part,std::path::Component::Normal(s) if s.to_string_lossy().contains(':'))){
            return Err(failure("Invalid module path"));
        }
        let path = path
            .canonicalize()
            .map_err(|_| failure(format!("Cannot locate {url}")))?;
        if !path.starts_with(root)
            || !matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("js" | "mjs" | "json")
            )
        {
            return Err(failure(
                "Imports must be .js, .mjs or .json files inside the entry directory",
            ));
        }
        let src = read_source(&path).map_err(failure)?;
        self.add(url.clone(), &src).map_err(failure)?;
        Ok(self.texts.borrow()[url].clone())
    }

    pub(crate) fn module(&self, url: Url, json: bool, ctx: &mut Context) -> JsResult<Module> {
        if url.path().ends_with(".json") != json {
            return Err(failure("JSON modules require a .json URL and type: 'json'"));
        }
        if let Some(m) = self.parsed.borrow().get(&url) {
            return Ok(m.clone());
        }
        if self.root.is_none()
            && !self.texts.borrow().contains_key(&url)
            && let Some(provider) = self.provider.borrow().clone()
        {
            let body = provider(&url, json).map_err(failure)?;
            self.add(url.clone(), &body).map_err(failure)?;
        }
        let text = self.text(&url)?;
        let content = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let module = if json {
            Module::parse_json(JsString::from(content), ctx)?
        } else {
            Module::parse(
                Source::from_bytes(content).with_path(Path::new(url.as_str())),
                None,
                ctx,
            )?
        };
        self.parsed.borrow_mut().insert(url, module.clone());
        Ok(module)
    }
}

impl ModuleLoader for Loader {
    async fn load_imported_module(
        self: Rc<Self>,
        referrer: Referrer,
        request: ModuleRequest,
        context: &RefCell<&mut Context>,
    ) -> JsResult<Module> {
        let spec = request
            .specifier()
            .to_std_string()
            .map_err(|_| failure("Invalid module specifier"))?;
        if spec.len() > 8192
            || spec.contains('\\')
            || spec.chars().any(char::is_control)
            || !(spec.starts_with("./")
                || spec.starts_with("../")
                || spec.starts_with('/')
                || Url::parse(&spec).is_ok())
        {
            return Err(failure(format!("Unsupported module specifier {spec:?}")));
        }
        let base = referrer
            .path()
            .and_then(Path::to_str)
            .and_then(|p| Url::parse(p).ok())
            .unwrap_or_else(|| self.base.clone());
        let url = base
            .join(&spec)
            .map_err(|_| failure("Cannot resolve import URL"))?;
        let json = match request.attributes() {
            [] => false,
            [a] if a.key() == &js_string!("type") && a.value() == &js_string!("json") => true,
            _ => return Err(failure("Unsupported import attributes")),
        };
        self.module(url, json, &mut context.borrow_mut())
    }
    fn init_import_meta(self: Rc<Self>, meta: &JsObject, module: &Module, ctx: &mut Context) {
        if let Some(path) = module.path().and_then(Path::to_str) {
            let _ =
                meta.create_data_property_or_throw(js_string!("url"), JsString::from(path), ctx);
        }
    }
}
