use crate::{
    host::{self, Hooks, Jobs, Message},
    modules::Loader,
};
use boa_engine::{
    Context, JsError, JsResult, JsString, JsValue, Module, Script, Source,
    builtins::promise::PromiseState, object::builtins::JsPromise,
};
use serde::Serialize;
use std::{path::Path, rc::Rc};
use url::Url;

pub const MAX_SOURCE: usize = 4 * 1024 * 1024;
const BASE: &str = "https://waypoint.invalid/main.js";

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub kind: &'static str,
    pub value: String,
    pub console: Vec<Message>,
    pub errors: Vec<String>,
    pub dropped_messages: usize,
    pub jobs: usize,
}
impl Report {
    pub fn passed(&self) -> bool {
        self.errors.is_empty()
    }
    pub fn failure(reason: impl Into<String>) -> Self {
        Self {
            kind: "error",
            value: String::new(),
            console: vec![],
            errors: vec![reason.into()],
            dropped_messages: 0,
            jobs: 0,
        }
    }
}

/// Finite budgets per script or module evaluation. Use separate processes for hard deadlines.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub loop_iterations: u64,
    pub recursion: usize,
    pub jobs: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            loop_iterations: 5_000_000,
            recursion: 256,
            jobs: 20_000,
        }
    }
}

pub struct Engine {
    ctx: Context,
    base: Url,
    loader: Rc<Loader>,
    hooks: Rc<Hooks>,
    jobs: Rc<Jobs>,
}
impl Engine {
    /// Make a fresh script environment with no disk or network module loader.
    pub fn new() -> Result<Self, String> {
        Self::for_page(BASE, Limits::default())
    }

    pub fn for_page(base: &str, limits: Limits) -> Result<Self, String> {
        let base = Url::parse(base).map_err(|e| e.to_string())?;
        if !matches!(base.scheme(), "https" | "http")
            || !base.username().is_empty()
            || base.password().is_some()
        {
            return Err("Expected a page URL with no credentials".into());
        }
        Self::build(base, None, limits)
    }

    /// Opt in to reading regular local modules beneath the file's parent directory.
    pub fn for_file(path: &Path, limits: Limits) -> Result<Self, String> {
        let path = path
            .canonicalize()
            .map_err(|e| format!("{} • {e}", path.display()))?;
        if !path.is_file() {
            return Err("The entry is not a regular file".into());
        }
        let base = Url::from_file_path(&path).map_err(|_| "Invalid entry path")?;
        let root = path.parent().ok_or("Missing entry directory")?.to_owned();
        Self::build(base, Some(root), limits)
    }

    fn build(base: Url, root: Option<std::path::PathBuf>, limits: Limits) -> Result<Self, String> {
        if limits.loop_iterations == 0 || !(1..=512).contains(&limits.recursion) || limits.jobs == 0
        {
            return Err("Use positive limits and a recursion limit at most 512".into());
        }
        let hooks = Rc::new(Hooks::default());
        let jobs = Rc::new(Jobs::new(limits.jobs));
        let loader = Rc::new(Loader::new(base.clone(), root));
        let mut ctx = Context::builder()
            .can_block(false)
            .host_hooks(hooks.clone())
            .job_executor(jobs.clone())
            .module_loader(loader.clone())
            .build()
            .map_err(|e| e.to_string())?;
        ctx.runtime_limits_mut()
            .set_loop_iteration_limit(limits.loop_iterations);
        ctx.runtime_limits_mut()
            .set_recursion_limit(limits.recursion);
        host::install(&mut ctx).map_err(|e| e.to_string())?;
        crate::bytes::install(&mut ctx).map_err(|e| e.to_string())?;
        crate::dispose::install(&mut ctx).map_err(|e| e.to_string())?;
        crate::zip::install(&mut ctx).map_err(|e| e.to_string())?;
        crate::intl::install(&mut ctx).map_err(|e| e.to_string())?;
        Ok(Self {
            ctx,
            base,
            loader,
            hooks,
            jobs,
        })
    }

    /// Register sources after the host's loading, origin and policy checks.
    pub fn register(&self, spec: &str, text: &str) -> Result<(), String> {
        let url = self.base.join(spec).map_err(|e| e.to_string())?;
        if !matches!(url.scheme(), "https" | "http" | "file")
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err("Invalid module URL".into());
        }
        self.loader.add(url, text)
    }

    /// Optional host callback for missing web modules. File loaders ignore it.
    pub fn set_module_provider(
        &self,
        provider: impl Fn(&Url, bool) -> Result<String, String> + 'static,
    ) {
        self.loader.provider.replace(Some(Rc::new(provider)));
    }

    /// Binding point for trusted Rust hosts. The host owns the lifetime and thread.
    /// Disable string-based code generation for this realm.
    pub fn disable_string_compilation(&self) {
        self.hooks.block_strings.set(true);
    }
    pub fn context(&mut self) -> &mut Context {
        &mut self.ctx
    }
    pub fn base(&self) -> &Url {
        &self.base
    }
    pub fn collect_garbage(&mut self) {
        boa_gc::force_collect();
    }

    fn start(&self) {
        self.jobs.reset();
        host::reset(&self.ctx);
    }

    fn finish(&mut self, completion: JsResult<JsValue>, module: bool) -> Report {
        let drained = self.ctx.run_jobs();
        self.ctx.clear_kept_objects();
        let (console, dropped_messages, mut errors) = host::collect(&self.ctx);
        if self.jobs.overflow.get() {
            errors.push("Microtask job limit exceeded".into());
        }
        if let Err(e) = drained {
            errors.push(format!("Jobs • {e}"));
        }
        let mut kind = "undefined";
        let mut value = String::new();
        match completion {
            Err(e) => errors.insert(0, e.to_string()),
            Ok(v) => {
                let result = if let Some(promise) = v
                    .as_object()
                    .and_then(|obj| JsPromise::from_object(obj).ok())
                {
                    match promise.state() {
                        PromiseState::Pending => {
                            if module {
                                errors.push("Top-level await did not settle".into());
                            }
                            kind = "pending";
                            value = "Promise { <pending> }".to_owned();
                            None
                        }
                        PromiseState::Rejected(reason) => {
                            if module {
                                errors.push(format!("Module • {}", JsError::from_opaque(reason)));
                            } else {
                                kind = "rejected";
                                value = host::render(&reason);
                            }
                            None
                        }
                        PromiseState::Fulfilled(val) => Some(val),
                    }
                } else {
                    Some(v)
                };
                if let Some(v) = result {
                    kind = v.type_of();
                    value = host::render(&v);
                }
            }
        }
        for error in self.hooks.errors() {
            let already_reported =
                error
                    .strip_prefix("Unhandled rejection • ")
                    .is_some_and(|reason| {
                        errors
                            .iter()
                            .any(|e| e.strip_prefix("Module • ") == Some(reason))
                    });
            if !already_reported {
                errors.push(error);
            }
        }
        if !errors.is_empty() {
            kind = "error";
        }
        Report {
            kind,
            value,
            console,
            errors,
            dropped_messages,
            jobs: self.jobs.count(),
        }
    }

    /// Execute a classic script using this page's script URL.
    pub fn eval(&mut self, code: &str) -> Report {
        let url = self.base.clone();
        self.eval_at(url.as_str(), code)
    }
    /// Execute an external script using its URL as the base for dynamic imports.
    pub fn eval_at(&mut self, name: &str, code: &str) -> Report {
        if code.len() > MAX_SOURCE {
            return Report::failure("Source exceeds 4 MiB");
        }
        let Ok(url) = self.base.join(name) else {
            return Report::failure("Invalid script URL");
        };
        self.start();
        let result = self
            .ctx
            .eval(Source::from_bytes(code).with_path(Path::new(url.as_str())));
        self.finish(result, false)
    }
    /// Run a registered or local module. Reusing a module URL reuses its evaluated instance.
    pub fn module(&mut self, spec: &str) -> Report {
        let Ok(url) = self.base.join(spec) else {
            return Report::failure("Invalid module URL");
        };
        self.start();
        let result = self
            .loader
            .module(url, false, &mut self.ctx)
            .map(|m| m.load_link_evaluate(&mut self.ctx).into());
        self.finish(result, true)
    }

    /// Call a global function with structured data instead of interpolating JavaScript.
    pub fn call(&mut self, name: &str, args: &[serde_json::Value]) -> Report {
        self.start();
        let result = (|| {
            let global = self.ctx.global_object();
            let f = global
                .get(JsString::from(name), &mut self.ctx)?
                .as_callable()
                .ok_or_else(|| {
                    boa_engine::JsNativeError::typ().with_message("Global is not callable")
                })?;
            let argv = args
                .iter()
                .map(|value| JsValue::from_json(value, &mut self.ctx))
                .collect::<JsResult<Vec<_>>>()?;
            f.call(&JsValue::undefined(), &argv, &mut self.ctx)
        })();
        self.finish(result, false)
    }
}

/// Parse without evaluating, resolving imports or changing an existing realm.
pub fn check(source: &str, as_module: bool) -> Result<(), String> {
    if source.len() > MAX_SOURCE {
        return Err("Source exceeds 4 MiB".into());
    }
    let mut engine = Engine::new()?;
    let src = Source::from_bytes(source);
    let result = if as_module {
        Module::parse(src, None, &mut engine.ctx).map(|_| ())
    } else {
        Script::parse(src, None, &mut engine.ctx).map(|_| ())
    };
    result.map_err(|e| e.to_string())
}
