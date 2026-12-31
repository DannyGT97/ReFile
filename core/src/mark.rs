//! Marca de «descargado de internet» (`Zone.Identifier`). Es lo que hace que Windows avise antes de
//! abrir algo que viene de fuera, así que no se debe perder al extraer ni al copiar.

use crate::winfs::{drive_letter, volume};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Discos que vienen de una imagen descargada: sus archivos no pueden llevar marca propia.
static DRIVES: Mutex<BTreeMap<char, Vec<u8>>> = Mutex::new(BTreeMap::new());

fn stream(file: &Path) -> PathBuf {
    let mut s = file.as_os_str().to_owned();
    s.push(":Zone.Identifier");
    s.into()
}

fn drives() -> std::sync::MutexGuard<'static, BTreeMap<char, Vec<u8>>> {
    DRIVES.lock().unwrap_or_else(|e| e.into_inner())
}

/// Apunta que lo de ese disco vale como lo que valga `image`. Con `None` se olvida.
pub fn drive(letter: char, image: Option<&Path>) {
    let mark = image.and_then(of);
    match mark {
        Some(m) => drives().insert(letter.to_ascii_uppercase(), m),
        None => drives().remove(&letter.to_ascii_uppercase()),
    };
}

/// La que le toca por estar en un disco marcado.
pub fn inherited(path: &Path) -> Option<Vec<u8>> {
    drives().get(&drive_letter(path)?.to_ascii_uppercase()).cloned()
}

/// La del archivo o, si no tiene, la de su disco.
pub fn of(path: &Path) -> Option<Vec<u8>> {
    std::fs::read(stream(path)).ok().filter(|m| m.len() < 64 << 10).or_else(|| inherited(path))
}

/// La pone en `path`. En discos que no admiten marcas (USB en exFAT) no hay nada que hacer.
pub fn put(path: &Path, mark: &[u8]) -> io::Result<()> {
    std::fs::write(stream(path), mark).or_else(|e| {
        let able = drive_letter(path).and_then(volume).is_none_or(|v| matches!(v.filesystem.as_str(), "NTFS" | "ReFS"));
        if able { Err(e) } else { Ok(()) }
    })
}
