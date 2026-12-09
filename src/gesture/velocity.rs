use std::{collections::VecDeque, time::Instant};

use crate::Point;

const WINDOW: f64 = 0.120;
const CAPACITY: usize = 32;
const WEIGHT_DECAY: f64 = 12.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct FrameTime {
  sensor: Option<f64>,
  arrival: Instant,
}

impl FrameTime {
  pub(super) fn new(sensor: f64) -> Self {
    Self {
      sensor: (sensor.is_finite() && sensor >= 0.0).then_some(sensor),
      arrival: Instant::now(),
    }
  }

  pub(super) fn since(self, previous: Self) -> f64 {
    match (self.sensor, previous.sensor) {
      (Some(now), Some(previous)) => now - previous,
      _ => self.arrival.saturating_duration_since(previous.arrival).as_secs_f64(),
    }
  }
}

#[derive(Debug)]
pub(super) struct SwipeVelocity(VecDeque<(FrameTime, Point)>);

impl SwipeVelocity {
  pub(super) fn new() -> Self { Self(VecDeque::with_capacity(CAPACITY)) }

  pub(super) fn clear(&mut self) { self.0.clear(); }

  pub(super) fn record(&mut self, time: FrameTime, position: Point) {
    if let Some((previous, last_position)) = self.0.back_mut() {
      let dt = time.since(*previous);
      if time.sensor.is_some() != previous.sensor.is_some() || dt < 0.0 {
        self.clear();
      } else if dt == 0.0 {
        *previous = time;
        *last_position = position;
        return;
      }
    }
    if self.0.len() == CAPACITY {
      self.0.pop_front();
    }
    self.0.push_back((time, position));
  }

  pub(super) fn at_release(&self, time: FrameTime) -> Point {
    let Some(&(newest, last)) = self.0.back() else { return Point::ZERO };
    let release_gap = time.since(newest);
    if !(0.0..=WINDOW).contains(&release_gap) {
      return Point::ZERO;
    }

    // Center both axes and time on the newest sample.
    let (mut w, mut t, mut tt, mut x, mut y, mut tx, mut ty) = (1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for &(sample_time, position) in self.0.iter().rev().skip(1) {
      let age = newest.since(sample_time);
      if age + release_gap > WINDOW {
        break;
      }
      let weight = (-WEIGHT_DECAY * age).exp();
      let time = -age;
      let dx = f64::from(position.x) - f64::from(last.x);
      let dy = f64::from(position.y) - f64::from(last.y);
      w += weight;
      t += weight * time;
      tt += weight * time * time;
      x += weight * dx;
      y += weight * dy;
      tx += weight * time * dx;
      ty += weight * time * dy;
    }
    let denominator = w * tt - t * t;
    if denominator <= 0.0 {
      return Point::ZERO;
    }
    let velocity = Point::new(((w * tx - t * x) / denominator) as f32, ((w * ty - t * y) / denominator) as f32);
    if velocity.x.is_finite() && velocity.y.is_finite() { velocity } else { Point::ZERO }
  }
}
