//! Device inventory, hardware sessions, firmware control and recovery.
pub use rimepilot_core::{fan_curve, protocol};
pub mod broker;
pub mod charge;
pub mod conflicts;
pub mod controller;
pub mod device;
pub mod eco_limits;
pub mod inspection;
pub mod profiles;
pub mod settings;
pub mod status_report;
pub mod system;
pub mod wmi;
