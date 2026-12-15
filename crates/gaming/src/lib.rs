//! Optional frame timing worker and ETW capture.
mod capture;
mod trace;
pub use capture::*;
pub use trace::now;
