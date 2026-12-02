//! `vld_data::sea_orm`: SeaORM tests (the entities use
//! `vld_data::sea_orm::sea_orm`); saves go through SeaORM's `MockDatabase`.

use vld_data::sea_orm as vld_sea;

mod common;
mod model_values;
mod story_active;
mod story_feature_types;
mod story_native_enums;
mod story_save;
