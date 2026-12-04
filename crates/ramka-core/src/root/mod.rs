//! Root: [`registry`] (item/trigger registries, close target, focus return; C-REGISTRY) and [`lifecycle`]
//! (state machine + morph orchestration; C-ROOT). **Module layout frozen (W0-SKEL).**

pub mod lifecycle;
pub mod registry;

pub use lifecycle::{BeforeOpenResult, Root, RootConfig, RootFacts, RootOut, RootView};
pub use registry::{ItemSpec, Registry, RegistryEvent, TriggerSpec};
