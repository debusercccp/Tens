//! Tens: motore grafico 3D minimale su wgpu e winit.
//!
//! Libreria condivisa tra il binario e i test di integrazione.
//!
//! Durante lo sviluppo dello scheletro molti elementi pubblici non sono ancora
//! collegati. Rimuovi questa riga quando la superficie API e stabilizzata.
#![allow(dead_code)]

pub mod app;
pub mod engine;
pub mod input;
pub mod renderer;
pub mod scene;
pub mod time;
