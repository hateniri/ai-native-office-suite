//! Per-thread rendezvous points for the opt-in durability adapter.
use std::cell::OnceCell;

type Hook = Box<dyn Fn(&'static str)>;
thread_local! {
    static HOOK: OnceCell<Hook> = const { OnceCell::new() };
}

pub fn install(hook: impl Fn(&'static str) + 'static) {
    HOOK.with(|slot| assert!(slot.set(Box::new(hook)).is_ok()));
}

pub fn reach(point: &'static str) {
    HOOK.with(|slot| {
        if let Some(hook) = slot.get() {
            hook(point);
        }
    });
}
