use std::sync::atomic::Ordering;

use super::{inner::callback_inner, stream::FrameRef};
use crate::{Contact, ContactState, PathEvent, ffi::*};

pub(super) unsafe extern "C" fn contact_frame_callback(device: MTDeviceRef, data: *mut Contact, count: i32, timestamp: f64, _frame: i32, refcon: *mut std::ffi::c_void) {
  if count < 0 || (data.is_null() && count != 0) {
    return;
  }
  let token = refcon.addr();
  let Some(inner) = callback_inner(token, device) else {
    return;
  };

  let mut subscribers = inner.contact_subscribers.lock().unwrap_or_else(|e| e.into_inner());
  if inner.contact_registration.load(Ordering::Acquire) != token || subscribers.is_empty() {
    return;
  }

  // Borrow the framework buffer; only queue-backed consumers copy it.
  let contacts = if count == 0 { &[] } else { unsafe { std::slice::from_raw_parts(data, count as usize) } };
  let frame = FrameRef { contacts, timestamp };
  subscribers.retain(|weak| {
    if let Some(sink) = weak.upgrade() {
      sink.deliver(&inner, frame);
      true
    } else {
      false
    }
  });
}

pub(super) unsafe extern "C" fn path_callback(device: MTDeviceRef, path_id: isize, stage: isize, contact: *mut Contact, refcon: *mut std::ffi::c_void) {
  if contact.is_null() {
    return;
  }
  let token = refcon.addr();
  let Some(inner) = callback_inner(token, device) else {
    return;
  };
  let mut subscribers = inner.path_subscribers.lock().unwrap_or_else(|e| e.into_inner());
  if inner.path_registration.load(Ordering::Acquire) != token || subscribers.is_empty() {
    return;
  }

  let event = PathEvent {
    path_id: path_id.max(0) as usize,
    stage: ContactState::from_raw(stage as i32),
    contact: unsafe { *contact },
  };
  subscribers.retain(|weak| {
    if let Some(queue) = weak.upgrade() {
      queue.push(event);
      true
    } else {
      false
    }
  });
}
