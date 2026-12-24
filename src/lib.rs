//! Building blocks of Mochipill.
//!
//! `anim`, `layout` and `model` are plain logic with no Windows calls, so they
//! can be unit tested. `apps`, `media`, `audio`, `system` and `render` talk to
//! Windows.

pub mod anim;
pub mod apps;
pub mod audio;
pub mod layout;
pub mod media;
pub mod model;
pub mod render;
pub mod system;
