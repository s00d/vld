//! `vld_data::redis`: redis tests through an in-memory fake Redis server
//! (`common::FakeRedis`, which speaks the real RESP command encoding).

use vld_data::redis as vld_redis;

mod common;
mod model_commands;
mod story_async;
mod story_commands;
mod story_rejects;
