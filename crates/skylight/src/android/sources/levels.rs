//! Moves the level bars while something plays. Nothing is listened to, so the
//! bars dance by themselves. The thread waits while nothing is on show.

use super::{Levels, BANDS};
use crate::sources::{post, Event};
use std::time::Duration;

const FRAME: Duration = Duration::from_millis(66);

/// Heights of the bars, from 0 to 1, after `frame` frames.
fn dance(frame: u32) -> [f32; BANDS] {
    const QUICK: [f64; BANDS] = [7.1, 9.3, 8.2, 11.0, 9.9, 12.4];
    const SLOW: [f64; BANDS] = [3.1, 4.3, 2.6, 5.2, 3.7, 4.9];
    const REACH: [f64; BANDS] = [0.8, 0.95, 1.0, 0.9, 0.8, 0.7];
    let time = f64::from(frame) * FRAME.as_secs_f64();
    std::array::from_fn(|i| {
        let quick = (time * QUICK[i] + i as f64).sin();
        let slow = (time * SLOW[i]).sin();
        ((0.5 + 0.3 * quick + 0.2 * slow) * REACH[i]) as f32
    })
}

impl Levels {
    pub fn start() -> Self {
        let me = Self::default();
        let shared = me.clone();
        std::thread::spawn(move || {
            let mut frame = 0u32;
            loop {
                let (app, wake) = &*shared.0;
                let app = wake.wait_while(app.lock().unwrap(), |app| app.is_none()).unwrap().clone();
                let app = app.unwrap_or_default();
                while shared.wants(&app) {
                    post(Event::Levels(dance(frame)));
                    frame = frame.wrapping_add(1);
                    std::thread::sleep(FRAME);
                }
            }
        });
        me
    }
}
