//! Building blocks of Dynamic Window Island.
//!
//! `anim`, `layout` and `model` are plain logic with no Windows calls, so they
//! can be unit tested. `media`, `audio`, `system` and `render` talk to Windows.

pub mod anim;
pub mod audio;
pub mod layout;
pub mod media;
pub mod model;
pub mod render;
pub mod system;
