use std::{
  sync::{
    Arc,
    mpsc::{self, RecvTimeoutError},
  },
  time::Duration,
};

use crate::{Contact, PathEvent, queue::Queue};

#[derive(Clone, Copy)]
pub(crate) struct FrameRef<'a> {
  pub(crate) contacts: &'a [Contact],
  pub(crate) timestamp: f64,
}

pub(crate) struct OwnedFrame {
  pub(crate) contacts: Vec<Contact>,
  pub(crate) timestamp: f64,
}

impl From<FrameRef<'_>> for OwnedFrame {
  fn from(frame: FrameRef<'_>) -> Self {
    Self {
      contacts: frame.contacts.to_vec(),
      timestamp: frame.timestamp,
    }
  }
}

pub struct ContactStream {
  pub(super) queue: Arc<Queue<OwnedFrame>>,
}

impl ContactStream {
  pub fn recv(&self) -> Option<Vec<Contact>> { self.queue.recv().map(|frame| frame.contacts) }

  pub fn try_recv(&self) -> Option<Vec<Contact>> { self.queue.try_recv().map(|frame| frame.contacts) }

  pub fn recv_timeout(&self, timeout: Duration) -> Option<Vec<Contact>> { self.queue.recv_timeout(timeout).map(|frame| frame.contacts) }

  pub(crate) fn recv_deadline(&self, timeout: Duration) -> Result<OwnedFrame, RecvTimeoutError> { self.queue.recv_deadline(timeout) }

  pub fn into_receiver(self) -> mpsc::Receiver<Vec<Contact>> {
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
      let mut stream = self;
      for frame in &mut stream {
        if tx.send(frame).is_err() {
          break;
        }
      }
    });
    rx
  }
}

impl Iterator for ContactStream {
  type Item = Vec<Contact>;

  fn next(&mut self) -> Option<Self::Item> { self.recv() }
}

pub struct PathStream {
  pub(super) queue: Arc<Queue<PathEvent>>,
}

impl PathStream {
  pub fn recv(&self) -> Option<PathEvent> { self.queue.recv() }

  pub fn try_recv(&self) -> Option<PathEvent> { self.queue.try_recv() }
}

impl Iterator for PathStream {
  type Item = PathEvent;

  fn next(&mut self) -> Option<Self::Item> { self.queue.recv() }
}
