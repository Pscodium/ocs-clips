//! Gravação e corte de clipes. Não depende de Tauri: o app e o `clips-sim` usam o mesmo código.

pub mod h264;
pub mod mp4;
pub mod profile;
pub mod recorder;
pub mod ring;
pub mod save;
pub mod timeline;

pub use capture_sys as capture;
