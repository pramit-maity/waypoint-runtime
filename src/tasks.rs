use super::*;
#[derive(Default, Debug, Serialize)]
pub struct Run {
    pub clock_ms: u64,
    pub tasks: usize,
    pub remaining: usize,
    pub console: Vec<Message>,
    pub errors: Vec<String>,
    pub dropped_messages: usize,
}
impl Run {
    pub fn passed(&self) -> bool {
        self.errors.is_empty()
    }
    pub fn merge(&mut self, r: Report) {
        self.dropped_messages += r.dropped_messages;
        for m in r.console {
            if self.console.len() < 2048 {
                self.console.push(m)
            } else {
                self.dropped_messages += 1
            }
        }
        self.errors.extend(
            r.errors
                .into_iter()
                .take(128usize.saturating_sub(self.errors.len())),
        )
    }
}
#[derive(Clone)]
pub(crate) enum Action {
    Callback(JsObject, Vec<JsValue>, bool),
    Event(Option<NodeId>, &'static str, bool),
    Fetch(fetch::Delivery),
    Xhr(JsObject, u32),
    WebSocket(JsObject),
    Worker(
        &'static str,
        Option<(Url, network::Request)>,
        Option<serde_json::Value>,
    ),
}
pub(crate) struct Task {
    action: Action,
    repeat: Option<u64>,
}
pub(crate) fn schedule(at: u64, action: Action, repeat: Option<u64>, c: &Context) -> JsResult<u32> {
    let p = page(c);
    if p.tasks.borrow().len() + usize::from(p.active_interval.get().is_some()) >= 4096 {
        return Err(range("Too many pending tasks"));
    }
    let id = p.next_id.get();
    p.next_id
        .set(id.checked_add(1).ok_or_else(|| range("Identifier limit"))?);
    p.tasks
        .borrow_mut()
        .insert((at, id), Task { action, repeat });
    Ok(id)
}
fn timer(name: &str, _: &JsValue, a: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    if matches!(
        name,
        "clearTimeout" | "clearInterval" | "cancelAnimationFrame"
    ) {
        let id = a.get_or_undefined(0).to_u32(c)?;
        let frame = name == "cancelAnimationFrame";
        p.tasks.borrow_mut().retain(|(_, k), t| {
            *k != id || !matches!(t.action,Action::Callback(_,_,is_frame) if is_frame==frame)
        });
        if !frame && p.active_interval.get() == Some(id) {
            p.active_interval.set(None)
        }
        return void();
    }
    let f = a
        .get_or_undefined(0)
        .as_callable()
        .ok_or_else(|| typ("Expected a callback function"))?;
    let frame = name == "requestAnimationFrame";
    let delay = if frame {
        16 - p.clock.get() % 16
    } else {
        a.get_or_undefined(1).to_i32(c)?.max(0) as u64
    };
    let repeat = (name == "setInterval").then_some(delay.max(1));
    let args = if frame {
        vec![]
    } else {
        a.get(2..).unwrap_or_default().to_vec()
    };
    Ok(schedule(
        p.clock.get().saturating_add(delay),
        Action::Callback(f, args, frame),
        repeat,
        c,
    )?
    .into())
}
pub(crate) fn abort_fetches(signal: &JsObject, c: &mut Context) -> JsResult<()> {
    let mut canceled = Vec::new();
    page(c).tasks.borrow_mut().retain(|_, t| {
        if let Action::Fetch(f) = &t.action
            && f.signal.as_ref() == Some(signal)
        {
            canceled.push(f.clone());
            return false;
        }
        true
    });
    for item in canceled {
        fetch::deliver(item, c)?
    }
    Ok(())
}
fn tick(_: &JsValue, _: &[JsValue], c: &mut Context) -> Ret {
    let p = page(c);
    let action = p.pending.take().ok_or_else(|| typ("No host task"))?;
    match action {
        Action::Callback(f, mut a, frame) => {
            if frame {
                a.push((p.clock.get() as f64).into());
            }
            f.call(&c.global_object().into(), &a, c)?;
        }
        Action::Event(Some(id), "click", _) => dom::click(id, c)?,
        Action::Event(id, name, bubbles) => {
            let target = id.map_or_else(|| c.global_object(), |id| dom::wrap(id, c));
            events::fire(target, name, bubbles, false, c)?;
        }
        Action::Fetch(item) => fetch::deliver(item, c)?,
        Action::Xhr(o, id) => xhr::deliver(o, id, c)?,
        Action::WebSocket(o) => ws::step(o, c)?,
        Action::Worker(kind, req, data) => sw::dispatch(kind, req, data, c)?,
    }
    void()
}
impl Runtime {
    pub(crate) fn action(&mut self, task: Action) -> Report {
        self.state.pending.replace(Some(task));
        let mut r = self.engine.call(TASK_HOOK, &[]);
        self.finish(&mut r);
        r
    }
    /// Advance virtual time, retaining pending work when the task budget runs out.
    pub fn advance(&mut self, delta_ms: u64, max_tasks: usize) -> Run {
        let mut out = Run::default();
        let end = self.now_ms().saturating_add(delta_ms);
        let p = self.state.clone();
        loop {
            let first = p.tasks.borrow().first_key_value().map(|(k, _)| *k);
            let Some((when, id)) = first.filter(|(t, _)| *t <= end) else {
                p.clock.set(end);
                break;
            };
            if out.tasks >= max_tasks.min(100000) {
                out.errors
                    .push("Task budget reached, pending work retained".into());
                break;
            }
            let task = p.tasks.borrow_mut().remove(&(when, id)).expect("head task");
            p.clock.set(when);
            p.active_interval.set(task.repeat.map(|_| id));
            out.merge(self.action(task.action.clone()));
            if let Some(period) = task.repeat
                && p.active_interval.take() == Some(id)
                && let Some(next) = when.checked_add(period)
            {
                p.tasks.borrow_mut().insert((next, id), task);
            }
            out.tasks += 1;
        }
        out.clock_ms = self.now_ms();
        out.remaining = self.pending_tasks();
        out
    }
}
pub(crate) fn install(c: &mut Context) -> JsResult<()> {
    let w = c.global_object();
    methods(
        &w,
        &[
            ("setTimeout", 1),
            ("setInterval", 1),
            ("clearTimeout", 0),
            ("clearInterval", 0),
            ("requestAnimationFrame", 1),
            ("cancelAnimationFrame", 1),
        ],
        timer,
        c,
    )?;
    define(
        &w,
        TASK_HOOK,
        fun(TASK_HOOK, 0, NativeFunction::from_fn_ptr(tick), c),
        false,
        c,
    )?;
    let perf = JsObject::with_object_proto(c.intrinsics());
    method(
        &perf,
        "now",
        0,
        |_, _, c| Ok((page(c).clock.get() as f64).into()),
        c,
    )?;
    define(&perf, "timeOrigin", 0, false, c)?;
    define(&w, "performance", perf, false, c)
}
