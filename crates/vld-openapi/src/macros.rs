//! Exported macros, re-exported from their modules (`utoipa::impl_to_schema`,
//! `schemars::impl_json_schema`, `schemars::impl_vld_parse`).

#[cfg(feature = "utoipa")]
#[doc(hidden)]
#[macro_export]
macro_rules! __utoipa_impl_to_schema {
    (
        @impl
        $ty:ty,
        name: { $($name_method:tt)* },
        param_in: $param_in_override:expr $(,)?
    ) => {
        impl $crate::utoipa::utoipa::PartialSchema for $ty {
            fn schema() -> $crate::utoipa::utoipa::openapi::RefOr<$crate::utoipa::utoipa::openapi::schema::Schema> {
                $crate::utoipa::json_schema_to_schema(&<$ty>::json_schema())
            }
        }

        impl $crate::utoipa::utoipa::ToSchema for $ty {
            $($name_method)*

            fn schemas(
                schemas: &mut ::std::vec::Vec<(
                    ::std::string::String,
                    $crate::utoipa::utoipa::openapi::RefOr<$crate::utoipa::utoipa::openapi::schema::Schema>,
                )>,
            ) {
                // Inherent `__vld_nested_schemas` (from `vld::schema!` / derive) wins
                // over this trait fallback in `<T>::f()` path resolution.
                #[allow(unused_imports)]
                use $crate::__VldNestedSchemasFallback as _;
                for (name, schema_fn) in <$ty>::__vld_nested_schemas() {
                    let json = schema_fn();
                    schemas.push((name.to_string(), $crate::utoipa::json_schema_to_schema(&json)));
                }
            }
        }

        impl $crate::utoipa::utoipa::IntoParams for $ty {
            fn into_params(
                parameter_in_provider: impl Fn() -> Option<$crate::utoipa::utoipa::openapi::path::ParameterIn>,
            ) -> ::std::vec::Vec<$crate::utoipa::utoipa::openapi::path::Parameter> {
                let Some(parameter_in) = $crate::utoipa::resolve_parameter_in_with_override::<$ty>(
                    parameter_in_provider,
                    $param_in_override,
                ) else {
                    return ::std::vec::Vec::new();
                };
                $crate::utoipa::json_schema_to_params(&<$ty>::json_schema(), parameter_in)
            }
        }
    };
    ($ty:ty) => {
        $crate::__utoipa_impl_to_schema!(@impl $ty, name: {}, param_in: None);
    };
    ($ty:ty, $name:literal) => {
        $crate::__utoipa_impl_to_schema!(
            @impl
            $ty,
            name: {
                fn name() -> ::std::borrow::Cow<'static, str> {
                    ::std::borrow::Cow::Borrowed($name)
                }
            },
            param_in: None,
        );
    };
    ($ty:ty, query) => {
        $crate::__utoipa_impl_to_schema!(
            @impl
            $ty,
            name: {},
            param_in: Some($crate::utoipa::utoipa::openapi::path::ParameterIn::Query),
        );
    };
    ($ty:ty, path) => {
        $crate::__utoipa_impl_to_schema!(
            @impl
            $ty,
            name: {},
            param_in: Some($crate::utoipa::utoipa::openapi::path::ParameterIn::Path),
        );
    };
    ($ty:ty, header) => {
        $crate::__utoipa_impl_to_schema!(
            @impl
            $ty,
            name: {},
            param_in: Some($crate::utoipa::utoipa::openapi::path::ParameterIn::Header),
        );
    };
    ($ty:ty, cookie) => {
        $crate::__utoipa_impl_to_schema!(
            @impl
            $ty,
            name: {},
            param_in: Some($crate::utoipa::utoipa::openapi::path::ParameterIn::Cookie),
        );
    };
}

#[cfg(feature = "schemars")]
#[doc(hidden)]
#[macro_export]
macro_rules! __schemars_impl_json_schema {
    ($ty:ty) => {
        $crate::__schemars_impl_json_schema!($ty, stringify!($ty));
    };
    ($ty:ty, $name:expr) => {
        impl $crate::schemars::schemars::JsonSchema for $ty {
            fn schema_name() -> ::std::borrow::Cow<'static, str> {
                ::std::borrow::Cow::Borrowed($name)
            }

            fn schema_id() -> ::std::borrow::Cow<'static, str> {
                ::std::borrow::Cow::Owned(format!("{}::{}", module_path!(), $name))
            }

            fn json_schema(
                generator: &mut $crate::schemars::schemars::SchemaGenerator,
            ) -> $crate::schemars::schemars::Schema {
                // Inherent `__vld_nested_schemas` (from `vld::schema!` / derive) wins
                // over this trait fallback in `<T>::f()` path resolution.
                #[allow(unused_imports)]
                use $crate::__VldNestedSchemasFallback as _;
                $crate::schemars::__vld_json_schema(
                    generator,
                    <$ty>::json_schema(),
                    <$ty>::__vld_nested_schemas(),
                )
            }
        }
    };
}

#[cfg(feature = "schemars")]
#[doc(hidden)]
#[macro_export]
macro_rules! __schemars_impl_vld_parse {
    ($ty:ty) => {
        impl $crate::vld::schema::VldParse for $ty {
            fn vld_parse_value(
                value: &::serde_json::Value,
            ) -> ::std::result::Result<Self, $crate::vld::error::VldError> {
                let schema = $crate::schemars::generate_schemars::<$ty>();
                $crate::schemars::validate_with_schemars(&schema, value)?;
                ::serde_json::from_value(value.clone()).map_err(|e| {
                    $crate::vld::error::VldError::single(
                        $crate::vld::error::IssueCode::ParseError,
                        format!("Deserialization error: {}", e),
                    )
                })
            }
        }

        impl $crate::schemars::SchemarsValidate for $ty {}
    };
}
