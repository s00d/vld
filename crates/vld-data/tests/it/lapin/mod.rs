//! `vld_data::lapin`: lapin tests, connected to the in-memory AMQP broker
//! (`broker.rs`).

use vld_data::lapin as vld_lapin;

pub(crate) mod broker;
mod common;
mod model_queue;
mod story_publish;
mod story_settle;
