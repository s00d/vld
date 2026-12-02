//! Exported macros, re-exported from their modules
//! (`sea_orm::impl_vld_before_save`).

#[cfg(feature = "sea-orm")]
#[doc(hidden)]
#[macro_export]
macro_rules! __sea_impl_vld_before_save {
    ($active_model:ty, $schema:ty) => {
        $crate::__sea_impl_vld_before_save!($active_model, insert: $schema, update: $schema);
    };
    ($active_model:ty, insert: $ins_schema:ty, update: $upd_schema:ty) => {
        #[$crate::sea_orm::sea_orm::prelude::async_trait::async_trait]
        impl $crate::sea_orm::sea_orm::ActiveModelBehavior for $active_model {
            async fn before_save<C: $crate::sea_orm::sea_orm::ConnectionTrait>(
                self,
                _db: &C,
                insert: bool,
            ) -> Result<Self, $crate::sea_orm::sea_orm::DbErr> {
                if insert {
                    $crate::sea_orm::before_save::<$ins_schema, _>(&self)?;
                } else {
                    $crate::sea_orm::before_save::<$upd_schema, _>(&self)?;
                }
                Ok(self)
            }
        }
    };
}
