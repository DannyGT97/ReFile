//! Idioma de lo poco que el motor escribe en el disco o fuera de la ventana. Los mensajes salen
//! siempre en castellano y la interfaz los traduce (`ui/en.js`).

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn set_english(on: bool) {
    ENGLISH.store(on, Ordering::Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// El texto que toque: castellano o inglés.
pub fn pick<'a>(es: &'a str, en: &'a str) -> &'a str {
    if english() { en } else { es }
}
