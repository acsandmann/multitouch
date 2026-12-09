use std::{
  ptr::without_provenance_mut,
  sync::{Arc, Weak, atomic::Ordering},
};

use super::{
  Device,
  callbacks::{contact_frame_callback, path_callback},
  inner::{ContactSink, DeviceInner, registration_refcon, release_registration_refcon},
  stream::{ContactStream, OwnedFrame, PathStream},
};
use crate::{ffi::*, queue::Queue};

impl Device {
  pub fn contact_frames(&self) -> ContactStream {
    let queue: Arc<Queue<OwnedFrame>> = Queue::new(1);
    let weak = Arc::downgrade(&queue);
    self.add_contact_sink(weak);
    ContactStream { queue }
  }

  /// Adds a sink and installs the native callback when needed. A failed
  /// registration closes the sink so its consumer can observe disconnect.
  pub(crate) fn add_contact_sink(&self, sink: Weak<dyn ContactSink>) -> bool {
    let _run = self.inner.run_gate.lock().unwrap_or_else(|e| e.into_inner());
    self.inner.contact_subscribers.lock().unwrap_or_else(|e| e.into_inner()).push(sink);
    if self.inner.contact_registration.load(Ordering::Acquire) != 0 {
      return true;
    }

    let token = registration_refcon(&self.inner);
    self.inner.contact_registration.store(token, Ordering::Release);
    if unsafe { MTRegisterContactFrameCallbackWithRefcon(self.inner.raw, Some(contact_frame_callback), without_provenance_mut(token)) } {
      return true;
    }

    self.inner.contact_registration.store(0, Ordering::Release);
    release_registration_refcon(token);
    self.inner.close_contact_subscribers();
    false
  }

  pub fn paths(&self) -> PathStream {
    let _run = self.inner.run_gate.lock().unwrap_or_else(|e| e.into_inner());
    let queue = Queue::new(32);
    self.inner.path_subscribers.lock().unwrap_or_else(|e| e.into_inner()).push(Arc::downgrade(&queue));
    if self.inner.path_registration.load(Ordering::Acquire) == 0 {
      let token = registration_refcon(&self.inner);
      self.inner.path_registration.store(token, Ordering::Release);
      if !unsafe { MTRegisterPathCallbackWithRefcon(self.inner.raw, Some(path_callback), without_provenance_mut(token)) } {
        self.inner.path_registration.store(0, Ordering::Release);
        release_registration_refcon(token);
        self.inner.close_path_subscribers();
      }
    }
    PathStream { queue }
  }

  pub fn remove_contact_frame_callback(&self) {
    let _run = self.inner.run_gate.lock().unwrap_or_else(|e| e.into_inner());
    self.inner.remove_contact_frame_callback();
  }

  pub fn remove_path_callback(&self) {
    let _run = self.inner.run_gate.lock().unwrap_or_else(|e| e.into_inner());
    self.inner.remove_path_callback();
  }
}

impl DeviceInner {
  // The caller holds run_gate for these operations, including when stopping.
  pub(super) fn remove_contact_frame_callback(&self) {
    let token = self.contact_registration.swap(0, Ordering::AcqRel);
    if token != 0 {
      unsafe { MTUnregisterContactFrameCallback(self.raw, Some(contact_frame_callback)) };
      release_registration_refcon(token);
    }
    self.close_contact_subscribers();
  }

  pub(super) fn remove_path_callback(&self) {
    let token = self.path_registration.swap(0, Ordering::AcqRel);
    if token != 0 {
      unsafe { MTUnregisterPathCallbackWithRefcon(self.raw, Some(path_callback)) };
      release_registration_refcon(token);
    }
    self.close_path_subscribers();
  }

  fn close_contact_subscribers(&self) {
    let sinks = std::mem::take(&mut *self.contact_subscribers.lock().unwrap_or_else(|e| e.into_inner()));
    for sink in sinks.into_iter().filter_map(|weak| weak.upgrade()) {
      sink.close();
    }
  }

  fn close_path_subscribers(&self) {
    let queues = std::mem::take(&mut *self.path_subscribers.lock().unwrap_or_else(|e| e.into_inner()));
    for queue in queues.into_iter().filter_map(|weak| weak.upgrade()) {
      queue.close();
    }
  }
}
