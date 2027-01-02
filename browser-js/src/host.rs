use boa_engine::{
    Context, JsError, JsNativeError, JsObject, JsResult, JsString, JsValue, NativeFunction,
    builtins::{
        promise::Promise,
        promise::{OperationType, PromiseState},
    },
    context::HostHooks,
    job::{Job, JobExecutor, PromiseJob, SimpleJobExecutor},
    js_string,
    object::{ObjectInitializer, builtins::JsPromise},
    property::Attribute,
};
use serde::Serialize;
use std::{
    cell::{Cell, RefCell},
    fmt::{self, Write},
    rc::Rc,
    sync::atomic::Ordering,
};

const MAX_TEXT: usize = 64 * 1024;
const MAX_LOGS: usize = 512;

#[derive(Clone, Debug, Serialize)]
pub struct Message {
    pub level: &'static str,
    pub text: String,
}

struct Limited(String, usize);
impl Write for Limited {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let remaining = self.1 - self.0.len();
        if text.len() > remaining {
            self.0
                .push_str(&text[..text.floor_char_boundary(remaining)]);
            return Err(fmt::Error);
        }
        self.0.push_str(text);
        Ok(())
    }
}

pub(crate) fn render(v: &JsValue) -> String {
    if let Some(s) = v.as_string() {
        let mut text = s.to_std_string_escaped();
        text.truncate(text.floor_char_boundary(MAX_TEXT));
        return text;
    }
    let mut buf = Limited(String::new(), MAX_TEXT);
    let _ = write!(&mut buf, "{}", v.display());
    buf.0
}

#[derive(Default)]
struct Capture {
    logs: Vec<Message>,
    bytes: usize,
    dropped: usize,
    errors: Vec<String>,
}
pub(crate) fn reset(ctx: &Context) {
    if let Some(c) = ctx.get_data::<RefCell<Capture>>() {
        *c.borrow_mut() = Capture::default();
    }
}
pub(crate) fn collect(ctx: &Context) -> (Vec<Message>, usize, Vec<String>) {
    let c = ctx
        .get_data::<RefCell<Capture>>()
        .expect("capture installed")
        .take();
    (c.logs, c.dropped, c.errors)
}
fn emit(level: &'static str, args: &[JsValue], ctx: &mut Context) -> JsResult<JsValue> {
    let data = ctx
        .get_data::<RefCell<Capture>>()
        .expect("capture installed");
    let mut c = data.borrow_mut();
    if c.logs.len() >= MAX_LOGS || c.bytes >= MAX_TEXT {
        c.dropped += 1;
        return Ok(JsValue::undefined());
    }
    let mut line = Limited(String::new(), MAX_TEXT - c.bytes);
    for (i, v) in args.iter().enumerate() {
        if i != 0 && line.write_char(' ').is_err() {
            break;
        }
        if line.write_str(&render(v)).is_err() {
            break;
        }
    }
    c.bytes += line.0.len();
    c.logs.push(Message {
        level,
        text: line.0,
    });
    Ok(JsValue::undefined())
}
fn microtask(_: &JsValue, args: &[JsValue], ctx: &mut Context) -> JsResult<JsValue> {
    let f = args
        .first()
        .and_then(JsValue::as_callable)
        .ok_or_else(|| JsNativeError::typ().with_message("queueMicrotask needs a function"))?;
    let job = PromiseJob::new(move |ctx| {
        if let Err(e) = f.call(&JsValue::undefined(), &[], ctx) {
            let capture = ctx
                .get_data::<RefCell<Capture>>()
                .expect("capture installed");
            let mut c = capture.borrow_mut();
            if c.errors.len() < 16 {
                c.errors.push(format!("Microtask • {e}"));
            }
        }
        Ok(JsValue::undefined())
    });
    ctx.enqueue_job(job.into());
    Ok(JsValue::undefined())
}

pub(crate) fn install(ctx: &mut Context) -> JsResult<()> {
    ctx.insert_data(RefCell::new(Capture::default()));
    let mut init = ObjectInitializer::new(ctx);
    for level in ["log", "info", "warn", "error", "debug", "dir"] {
        init.function(
            NativeFunction::from_copy_closure(move |_, args, ctx| emit(level, args, ctx)),
            JsString::from(level),
            0,
        );
    }
    init.function(
        NativeFunction::from_copy_closure(|_, args, ctx| {
            if !args.first().is_some_and(JsValue::to_boolean) {
                let hint = JsValue::from(js_string!("Assertion failed"));
                let mut parts = vec![hint];
                parts.extend_from_slice(args.get(1..).unwrap_or_default());
                return emit("error", &parts, ctx);
            }
            Ok(JsValue::undefined())
        }),
        js_string!("assert"),
        1,
    );
    let console = init.build();
    ctx.register_global_property(
        js_string!("console"),
        console,
        Attribute::WRITABLE | Attribute::CONFIGURABLE,
    )?;
    ctx.register_global_builtin_callable(
        js_string!("queueMicrotask"),
        1,
        NativeFunction::from_fn_ptr(microtask),
    )?;
    Ok(())
}

#[derive(Default)]
pub(crate) struct Hooks {
    pub(crate) block_strings: Cell<bool>,
    rejected: RefCell<Vec<JsObject<Promise>>>,
    overflow: Cell<bool>,
}

impl HostHooks for Hooks {
    fn ensure_can_compile_strings(
        &self,
        _: boa_engine::realm::Realm,
        _: &[JsString],
        _: &JsString,
        _: bool,
        _: &mut Context,
    ) -> JsResult<()> {
        if self.block_strings.get() {
            return Err(JsNativeError::eval()
                .with_message("Dynamic code disabled by document policy")
                .into());
        }
        Ok(())
    }
    fn promise_rejection_tracker(
        &self,
        promise: &JsObject<Promise>,
        op: OperationType,
        _: &mut Context,
    ) {
        let mut rejected = self.rejected.borrow_mut();
        match op {
            OperationType::Handle => rejected.retain(|p| p != promise),
            OperationType::Reject if rejected.len() < 1024 => rejected.push(promise.clone()),
            OperationType::Reject => self.overflow.set(true),
        }
    }
    fn max_buffer_size(&self, _: &mut Context) -> u64 {
        64 * 1024 * 1024
    }
}
impl Hooks {
    pub(crate) fn errors(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.overflow.replace(false) {
            errors.push("Too many pending rejections".to_owned());
        }
        for p in self.rejected.take().into_iter().take(16) {
            if let PromiseState::Rejected(v) = JsPromise::from(p).state() {
                errors.push(format!("Unhandled rejection • {}", JsError::from_opaque(v)));
            }
        }
        errors
    }
}

pub(crate) struct Jobs {
    base: Rc<SimpleJobExecutor>,
    count: Cell<usize>,
    pub overflow: Cell<bool>,
    limit: usize,
}
impl Jobs {
    pub fn new(limit: usize) -> Self {
        Self {
            base: Rc::new(SimpleJobExecutor::new()),
            count: Cell::new(0),
            limit,
            overflow: Cell::new(false),
        }
    }
    pub fn reset(&self) {
        self.count.set(0);
        self.overflow.set(false);
    }
    pub fn count(&self) -> usize {
        self.count.get()
    }
}

impl JobExecutor for Jobs {
    fn enqueue_job(self: Rc<Self>, job: Job, context: &mut Context) {
        if self.count.get() >= self.limit {
            self.overflow.set(true);
            self.base
                .get_cancellation_token()
                .store(true, Ordering::Release);
            return;
        }
        self.count.set(self.count.get() + 1);
        self.base.clone().enqueue_job(job, context);
    }
    fn run_jobs(self: Rc<Self>, ctx: &mut Context) -> JsResult<()> {
        self.base.clone().run_jobs(ctx)
    }
}
