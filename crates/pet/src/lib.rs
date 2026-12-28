//! Oyen, the cat that lives on the bar. Nothing here knows about Windows: the program says where the
//! islands are and what is going on, and gets a picture, a place and sounds to play.
pub mod brain;
pub mod draw;
pub mod duet;
pub mod math;
pub mod mochi;
pub mod model;
pub mod rig;
pub mod sound;
pub mod talk;
pub mod toys;

pub const GLB: &[u8] = include_bytes!("../assets/Oyen.glb");
