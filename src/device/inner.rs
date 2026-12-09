use std::{
  collections::HashMap,
  sync::{
    Arc, Mutex, OnceLock, RwLock, Weak,
    atomic::{AtomicBool, AtomicUsize, Ordering},
  },
  time::Duration,
};

use super::stream::{FrameRef, OwnedFrame};
use crate::{PathEvent, RunMode, ffi::*, queue::Queue};

/// Shares Rust state when the same native device is wrapped more than once.
static DEVICES_BY_REF: OnceLock<RwLock<HashMap<usize, Weak<DeviceInner>>>> = OnceLock::new();
static CALLBACKS: OnceLock<RwLock<Callbacks>> = OnceLock::new();

struct Callbacks {
  next_token: usize,
  registrations: HashMap<usize, Arc<DeviceInner>>,
}

pub(super) fn registry() -> &'static RwLock<HashMap<usize, Weak<DeviceInner>>> { DEVICES_BY_REF.get_or_init(|| RwLock::new(HashMap::new())) }

fn callbacks() -> &'static RwLock<Callbacks> {
  CALLBACKS.get_or_init(|| {
    RwLock::new(Callbacks {
      next_token: 1,
      registrations: HashMap::new(),
    })
  })
}

/// Native unregister removes the callback slot without draining invocations
/// already in flight. An opaque token lets a late callback look up the
/// registration without dereferencing a freed refcon.
pub(super) fn registration_refcon(inner: &Arc<DeviceInner>) -> usize {
  let mut callbacks = callbacks().write().unwrap_or_else(|e| e.into_inner());
  let token = callbacks.next_token;
  callbacks.next_token = token.checked_add(1).expect("callback tokens exhausted");
  callbacks.registrations.insert(token, Arc::clone(inner));
  token
}

pub(super) fn callback_inner(token: usize, device: MTDeviceRef) -> Option<Arc<DeviceInner>> {
  callbacks()
    .read()
    .unwrap_or_else(|e| e.into_inner())
    .registrations
    .get(&token)
    .filter(|inner| inner.raw == device)
    .cloned()
}

pub(super) fn release_registration_refcon(token: usize) {
  let registration = callbacks().write().unwrap_or_else(|e| e.into_inner()).registrations.remove(&token);
  drop(registration);
}

/// Receiver of raw contact frames, invoked directly on the framework's
/// callback thread. Implementations must be cheap and must not block.
pub(crate) trait ContactSink: Send + Sync {
  fn deliver(&self, device: &Arc<DeviceInner>, frame: FrameRef<'_>);

  /// Called when the device stops delivering frames to this sink.
  fn close(&self) {}

  fn reset(&self) {}
}

impl ContactSink for Queue<OwnedFrame> {
  #[inline]
  fn deliver(&self, _device: &Arc<DeviceInner>, frame: FrameRef<'_>) { self.push(frame.into()); }

  fn close(&self) { Queue::close(self); }
}

pub(crate) struct DeviceInner {
  pub(crate) raw: MTDeviceRef,
  pub(super) contact_registration: AtomicUsize,
  pub(super) path_registration: AtomicUsize,
  pub(super) contact_subscribers: Mutex<Vec<Weak<dyn ContactSink>>>,
  pub(super) path_subscribers: Mutex<Vec<Weak<Queue<PathEvent>>>>,
  pub(super) run_gate: Mutex<()>,
  pub(super) auto_restart_on_wake: AtomicBool,
  pub(super) wanted_running: AtomicBool,
}

unsafe impl Send for DeviceInner {}
unsafe impl Sync for DeviceInner {}

impl DeviceInner {
  pub(crate) fn raw_restart_after_wake(&self) {
    let _run = self.run_gate.lock().unwrap_or_else(|e| e.into_inner());
    if !self.auto_restart_on_wake.load(Ordering::Acquire) || !self.wanted_running.load(Ordering::Acquire) {
      return;
    }
    unsafe {
      let _ = MTDeviceStop(self.raw);
    }
    for sink in self.contact_subscribers.lock().unwrap_or_else(|e| e.into_inner()).iter().filter_map(Weak::upgrade) {
      sink.reset();
    }
    std::thread::sleep(Duration::from_secs(1));
    if self.wanted_running.load(Ordering::Acquire) {
      unsafe {
        let _ = MTDeviceStart(self.raw, RunMode::Verbose as i32);
      }
    }
  }
}

impl Drop for DeviceInner {
  fn drop(&mut self) {
    // A registration owns an Arc, so both callbacks have already been removed.
    unsafe { MTDeviceStop(self.raw) };
    let mut registry = registry().write().unwrap_or_else(|e| e.into_inner());
    let key = self.raw as usize;
    if registry.get(&key).is_some_and(|weak| std::ptr::eq(weak.as_ptr(), self as *const DeviceInner)) {
      registry.remove(&key);
    }
    drop(registry);
    unsafe { MTDeviceRelease(self.raw) };
  }
}
