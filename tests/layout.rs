use std::mem::{align_of, offset_of, size_of};

use multitouch::Contact;

#[test]
fn contact_matches_multitouchsupport_layout() {
  assert_eq!(size_of::<Contact>(), 96);
  assert_eq!(align_of::<Contact>(), 8);
  assert_eq!(offset_of!(Contact, frame), 0);
  assert_eq!(offset_of!(Contact, timestamp), 8);
  assert_eq!(offset_of!(Contact, id), 16);
  assert_eq!(offset_of!(Contact, normalized), 32);
  assert_eq!(offset_of!(Contact, total_capacitance), 48);
  assert_eq!(offset_of!(Contact, pressure), 52);
  assert_eq!(offset_of!(Contact, angle), 56);
  assert_eq!(offset_of!(Contact, major_axis), 60);
  assert_eq!(offset_of!(Contact, minor_axis), 64);
  assert_eq!(offset_of!(Contact, absolute), 68);
  assert_eq!(offset_of!(Contact, density), 92);
}
