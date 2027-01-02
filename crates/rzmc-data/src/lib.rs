pub mod extracted;
pub mod types;

pub mod v777 {
    include!(concat!(env!("OUT_DIR"), "/v777.rs"));
}

pub use v777 as latest;
