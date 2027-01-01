//! Motor de ReFile: propone cómo ordenar una carpeta, lo aplica y sabe deshacerlo.
//!
//! Reglas que ningún cambio debe romper:
//! 1. Nunca se sobrescribe un archivo.
//! 2. Nunca se borra un archivo del usuario: lo que sobra va a la cuarentena.
//! 3. El plan completo está en disco ANTES de mover el primer archivo.
//! 4. Restaurar mira lo que hay de verdad en el disco; el registro solo es una ayuda.

pub mod archive;
pub mod auto;
pub mod bin;
pub mod checkpoint;
pub mod files;
pub mod format;
pub mod guard;
pub mod lang;
pub mod mark;
pub mod plan;
pub mod rescue;
pub mod rules;
pub mod scan;
pub mod transfer;
pub mod usage;
pub mod winfs;

use std::sync::atomic::{AtomicBool, Ordering};

/// Avance de una operación larga y forma de cancelarla.
pub struct Job<'a> {
    pub progress: &'a (dyn Fn(&str, u64, u64) + Sync),
    pub cancel: &'a AtomicBool,
}

impl Job<'_> {
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}
