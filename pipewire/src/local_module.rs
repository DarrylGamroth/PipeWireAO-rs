// Copyright The pipewire-rs Contributors.
// SPDX-License-Identifier: MIT

//! Ownership of modules loaded into a local PipeWire context.

use std::{
    cell::Cell,
    ffi::{c_void, CStr},
    fmt, ptr,
    ptr::NonNull,
};

use crate::{context::ContextRc, properties::PropertiesBox, Error};

struct LocalModuleState {
    module: Cell<Option<NonNull<pw_sys::pw_impl_module>>>,
    listener: spa_sys::spa_hook,
    on_free: Cell<Option<Box<dyn FnOnce()>>>,
}

/// Unique owner of a module loaded into a local [`ContextRc`].
///
/// This is an implementation-side module, not the remote
/// [`Module`](crate::module::Module) proxy exposed through the registry. The
/// context is retained until after the module has been destroyed.
pub struct LocalModule {
    // The hook and callback data need a stable address until unlinked.
    state: Box<LocalModuleState>,
    context: ContextRc,
}

impl fmt::Debug for LocalModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocalModule")
            .field("loaded", &self.is_loaded())
            .finish_non_exhaustive()
    }
}

impl LocalModule {
    /// Load a module into `context`.
    ///
    /// PipeWire takes ownership of `properties`, including when loading
    /// fails. The module is destroyed when the returned owner is dropped.
    pub fn load(
        context: &ContextRc,
        name: &CStr,
        args: Option<&CStr>,
        properties: Option<PropertiesBox>,
    ) -> Result<Self, Error> {
        let args = args.map_or(ptr::null(), CStr::as_ptr);
        let properties = properties.map_or(ptr::null_mut(), PropertiesBox::into_raw);
        // SAFETY: ContextRc keeps the context live, the C strings remain live
        // for the call, and pw_context_load_module consumes properties. A
        // non-null result identifies a live pw_impl_module.
        let module = unsafe {
            pw_sys::pw_context_load_module(context.as_raw_ptr(), name.as_ptr(), args, properties)
        };
        let module = NonNull::new(module).ok_or(Error::CreationFailed)?;
        let mut state = Box::new(LocalModuleState {
            module: Cell::new(Some(module)),
            on_free: Cell::new(None),
            // SAFETY: An all-zero spa_hook is the required unregistered state.
            listener: unsafe { std::mem::zeroed() },
        });
        static EVENTS: pw_sys::pw_impl_module_events = pw_sys::pw_impl_module_events {
            version: pw_sys::PW_VERSION_IMPL_MODULE_EVENTS,
            destroy: None,
            free: Some(module_freed),
            initialized: None,
            registered: None,
        };
        // SAFETY: the live module retains the static event table and the
        // boxed state until our hook is unlinked in drop or module_freed.
        unsafe {
            pw_sys::pw_impl_module_add_listener(
                module.as_ptr(),
                &mut state.listener,
                &EVENTS,
                ptr::from_mut(state.as_mut()).cast::<c_void>(),
            );
        }
        Ok(Self {
            state,
            context: context.clone(),
        })
    }

    /// Whether the module is still live in the local context.
    #[must_use]
    pub fn is_loaded(&self) -> bool {
        self.state.module.get().is_some()
    }

    /// Observe native retirement while this owner is alive.
    ///
    /// The closure runs once on the context loop at the native free event,
    /// after the destroy hooks have run. It replaces any previous observer.
    /// If the module has already retired, the closure runs immediately.
    /// Dropping a live owner disarms the observer before unloading the module.
    /// The closure must not panic.
    pub fn on_free(&mut self, callback: impl FnOnce() + 'static) {
        if self.is_loaded() {
            self.state.on_free.set(Some(Box::new(callback)));
        } else {
            callback();
        }
    }

    /// Return the context that owns this module.
    #[must_use]
    pub fn context(&self) -> &ContextRc {
        &self.context
    }
}

impl Drop for LocalModule {
    fn drop(&mut self) {
        let Some(module) = self.state.module.take() else {
            // Native retirement already unlinked the hook.
            return;
        };
        // Unregister before initiating destruction so our callback cannot run
        // through a partially dropped LocalModule. LocalModule is the unique
        // remaining owner of this live module, and its ContextRc remains live.
        spa::utils::hook::remove(self.state.listener);
        unsafe { pw_sys::pw_impl_module_destroy(module.as_ptr()) };
    }
}

unsafe extern "C" fn module_freed(data: *mut c_void) {
    // SAFETY: data is the stable LocalModuleState allocation registered by
    // LocalModule::load. PipeWire invokes this callback before it removes the
    // listener and before LocalModule can release that allocation.
    let state = unsafe { &*(data.cast::<LocalModuleState>()) };
    state.module.set(None);
    // The observer may drop the Rust owner. Detach before calling it so
    // native list cleanup never visits storage that the observer released.
    spa::utils::hook::remove(state.listener);
    let callback = state.on_free.take();
    if let Some(callback) = callback {
        callback();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loop_::{LoopRc, Timeout};
    use std::{
        cell::RefCell,
        rc::Rc,
        time::{Duration, Instant},
    };

    fn load(context: &ContextRc) -> LocalModule {
        LocalModule::load(context, c"libpipewire-module-profiler", None, None).unwrap()
    }

    fn retire(module: &LocalModule) {
        let ptr = module.state.module.get().unwrap();
        // SAFETY: the test owns this live module and services its local loop.
        unsafe { pw_sys::pw_impl_module_schedule_destroy(ptr.as_ptr()) };
    }

    fn dispatch(event_loop: &LoopRc, done: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while !done() {
            assert!(Instant::now() < deadline, "no module free event");
            assert!(event_loop.iterate(Timeout::Finite(Duration::from_millis(20))) >= 0);
        }
    }

    #[test]
    fn owner_drop_disarms_observer() {
        let event_loop = LoopRc::new(None).unwrap();
        let context = ContextRc::new(&event_loop, None).unwrap();
        let mut module = load(&context);
        let observed = Rc::new(Cell::new(false));
        let seen = observed.clone();
        module.on_free(move || seen.set(true));
        assert!(module.is_loaded());
        drop(module);
        assert!(!observed.get());
    }

    #[test]
    fn native_retirement_notifies_once_and_invalidates_owner() {
        let event_loop = LoopRc::new(None).unwrap();
        let context = ContextRc::new(&event_loop, None).unwrap();
        let mut module = load(&context);
        let calls = Rc::new(Cell::new(0));
        let old = calls.clone();
        module.on_free(move || old.set(100));
        let seen = calls.clone();
        module.on_free(move || seen.set(seen.get() + 1));
        retire(&module);
        dispatch(&event_loop, || !module.is_loaded());
        assert_eq!(calls.get(), 1);
        let late = calls.clone();
        module.on_free(move || late.set(late.get() + 1));
        assert_eq!(calls.get(), 2);
        drop(module);
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn observer_can_release_its_owner() {
        let event_loop = LoopRc::new(None).unwrap();
        let context = ContextRc::new(&event_loop, None).unwrap();
        let owner = Rc::new(RefCell::new(Some(load(&context))));
        let weak = Rc::downgrade(&owner);
        owner.borrow_mut().as_mut().unwrap().on_free(move || {
            weak.upgrade().unwrap().borrow_mut().take();
        });
        retire(owner.borrow().as_ref().unwrap());
        dispatch(&event_loop, || owner.borrow().is_none());
    }
}
