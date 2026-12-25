// SPDX-License-Identifier: GPL-3.0-only
//! The application object, and the short vibration on key presses (feedbackd, Android's
//! haptic feedback).

use std::cell::RefCell;


thread_local! {
    static APP: RefCell<Option<adw::Application>> = const { RefCell::new(None) };
}

pub fn set(app: &adw::Application) {
    APP.with(|a| a.replace(Some(app.clone())));
}

pub fn get() -> Option<adw::Application> {
    APP.with(|a| a.borrow().clone())
}

/// A short tick through feedbackd ("Vibrate on key press"). Does nothing without feedbackd.
pub fn key_tick() {
    if !crate::data::settings::load().key_haptics {
        return;
    }
    haptic(crate::haptic::TOUCH);
}

/// Plays a feedbackd event (a switch flipped, a tab changed), like Android's haptic feedback.
pub fn haptic(event: &'static str) {
    crate::haptic::haptic(crate::app_id(), event);
}
