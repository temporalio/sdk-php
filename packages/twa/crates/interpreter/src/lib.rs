mod engine;
pub mod host;
pub mod number;
pub mod value;

pub use engine::bound;
pub use engine::object;
pub use engine::run;
pub use engine::sound;

pub struct Report {
    pub printed: Vec<u8>,
    pub unknown: Option<value::Unknown>,
}
