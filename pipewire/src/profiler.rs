// Copyright The pipewire-rs Contributors.
// SPDX-License-Identifier: MIT

// Adapted from dimtpap/pipewire-rs, coppwr-next at 045dc70.

//! Client-side profiling on a PipeWire context.
//!
//! Load `libpipewire-module-profiler` in the client context with
//! [`LocalModule`](crate::local_module::LocalModule) before binding the
//! profiler global. Keep that module alive until the proxies are gone.
//! Binding starts collection on the server. Drop the proxy to stop it
//! when no other clients are bound.

use std::{ffi::c_void, ptr, rc::Rc};

use spa::{pod::Pod, utils::result::SpaResult};

use crate::{
    proxy::{Listener, Proxy, ProxyT},
    types::ObjectType,
    Error,
};

/// Proxy for the profiler global.
#[derive(Debug)]
pub struct Profiler {
    proxy: Proxy,
}

impl ProxyT for Profiler {
    fn type_() -> ObjectType {
        ObjectType::Profiler
    }

    fn upcast(self) -> Proxy {
        self.proxy
    }

    fn upcast_ref(&self) -> &Proxy {
        &self.proxy
    }

    unsafe fn from_proxy_unchecked(proxy: Proxy) -> Self
    where
        Self: Sized,
    {
        Self { proxy }
    }
}

impl Profiler {
    /// Configure a listener on the context loop.
    #[must_use = "Use the builder to register a profile callback"]
    pub fn add_listener_local(&self) -> ProfilerListenerLocalBuilder<'_> {
        ProfilerListenerLocalBuilder {
            profiler: self,
            callback: None,
        }
    }
}

type ProfileCallback = Rc<dyn Fn(&Pod)>;

/// Builder for a single local profile listener.
pub struct ProfilerListenerLocalBuilder<'a> {
    profiler: &'a Profiler,
    callback: Option<ProfileCallback>,
}

impl<'a> ProfilerListenerLocalBuilder<'a> {
    /// Receive a borrowed SPA struct containing zero or more profiler objects.
    ///
    /// Use `pod.as_struct()?.fields()` to inspect the batch, or copy
    /// `pod.as_bytes()` to retain it. Null notifications are ignored.
    /// As with other native event callbacks, the closure must not panic.
    #[must_use]
    pub fn profile(mut self, callback: impl Fn(&Pod) + 'static) -> Self {
        self.callback = Some(Rc::new(callback));
        self
    }

    /// Register the callback. Fails if no callback was configured, the
    /// extension is unavailable, or the native interface rejects the listener.
    pub fn register(self) -> Result<ProfilerListener<'a>, Error> {
        let mut callback = Box::new(self.callback.ok_or(Error::CreationFailed)?);
        // SAFETY: zero is the initial state of an unregistered SPA hook.
        let mut hook = Box::new(unsafe { std::mem::zeroed::<spa_sys::spa_hook>() });
        // SAFETY: the typed proxy has the profiler interface. PipeWire retains
        // the stable hook and callback addresses only on successful registration.
        let result = unsafe {
            let iface = self
                .profiler
                .proxy
                .as_ptr()
                .cast::<spa_sys::spa_interface>();
            let cb = &(*iface).cb;
            let methods = cb.funcs.cast::<pw_sys::pw_profiler_methods>().as_ref();
            match methods.and_then(|m| m.add_listener) {
                Some(add) => add(
                    cb.data,
                    hook.as_mut(),
                    &EVENTS,
                    ptr::from_mut(callback.as_mut()).cast(),
                ),
                None => -libc::ENOTSUP,
            }
        };
        SpaResult::from_c(result).into_result()?;
        Ok(ProfilerListener {
            _profiler: self.profiler,
            hook,
            _callback: callback,
        })
    }
}

/// Listener tied to the proxy that owns its native hook list.
#[must_use = "Dropping the listener unregisters the callback"]
pub struct ProfilerListener<'a> {
    _profiler: &'a Profiler,
    hook: Box<spa_sys::spa_hook>,
    // PipeWire needs a stable address for the fat callback pointer.
    _callback: Box<ProfileCallback>,
}

impl Listener for ProfilerListener<'_> {}

impl Drop for ProfilerListener<'_> {
    fn drop(&mut self) {
        spa::utils::hook::remove(*self.hook);
    }
}

static EVENTS: pw_sys::pw_profiler_events = pw_sys::pw_profiler_events {
    version: pw_sys::PW_VERSION_PROFILER_EVENTS,
    profile: Some(profile),
};

unsafe extern "C" fn profile(data: *mut c_void, pod: *const spa_sys::spa_pod) {
    if pod.is_null() {
        return;
    }
    // SAFETY: the listener owns this callback. Retain it across dispatch in
    // case the closure unregisters its own listener. The native batch is
    // valid only during this call and the closure cannot retain its borrow.
    let callback = unsafe { Rc::clone(&*data.cast::<ProfileCallback>()) };
    callback(unsafe { Pod::from_raw(pod) });
}
