//! Durable observations and trusted execution outside the pure language core.

pub mod acquisition;
pub mod bootstrap;
pub mod catalogue;
pub mod collection;
pub mod discovery;
pub mod identity;
pub mod knowledge;
pub mod lease;
pub mod method_worker;
pub mod methods;
pub mod model_context;
pub mod packets;
pub mod private_sqlite;
pub mod process;
mod record;
pub mod registered_assessment;
mod requirements;
pub mod reuse;
pub mod scheduler;
pub mod service;
pub mod store;
