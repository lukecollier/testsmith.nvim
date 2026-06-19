pub mod go_test;
pub mod java_junit;
pub mod java_junit4;
pub mod registry;
pub mod rust_native;
pub mod traits;
pub mod typescript_jest;
pub mod typescript_vitest;

pub use registry::TemplateRegistry;
pub use traits::{TemplateContext, TemplateGenerator};
