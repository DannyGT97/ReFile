//! La papelera de Windows: ver lo que hay, devolverlo a su sitio y borrarlo del todo.
//!
//! Cada elemento son dos archivos en `X:\$Recycle.Bin\<usuario>`: `$Rxxxxxx`, el original, e
//! `$Ixxxxxx`, la nota con su ruta y la fecha en que se borró.

use crate::guard::key;
use crate::winfs::{drive_letter, explain, filetime_ms, free_name, move_no_replace, occupied};
use crate::{Job, checkpoint::Problem};
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Ruta original, fecha de borrado y tamaño de una nota `$I`.
fn note(data: &[u8]) -> Option<(PathBuf, u64, u64)> {
    let u64_at = |i: usize| Some(u64::from_le_bytes(data.get(i..i + 8)?.try_into().ok()?));
    let text = match u64_at(0)? {
        1 => data.get(24..)?,
        2 => data.get(28..)?, // desde Windows 10 hay antes 4 bytes con la longitud
        _ => return None,
    };
    let wide: Vec<u16> = text.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    Some((String::from_utf16(&wide).ok()?.into(), u64_at(16)?, u64_at(8)?))
}

/// Devuelve a su sitio lo último que se mandó a la papelera desde `path`.
pub fn restore(path: &Path) -> Result<(), String> {
    let path = &crate::winfs::long_path(path);
    let gone = || "Ya no está en la papelera".to_string();
    let letter = drive_letter(path).ok_or_else(gone)?;
    // Solo se puede leer la carpeta del propio usuario; las demás se saltan solas.
    let (_, info, content) = std::fs::read_dir(format!(r"{letter}:\$Recycle.Bin")).map_err(|e| explain(&e))?
        .flatten()
        .filter_map(|user| std::fs::read_dir(user.path()).ok())
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let content = e.path().with_file_name(format!("$R{}", name.strip_prefix("$I")?));
            let (original, when, _) = note(&std::fs::read(e.path()).ok()?)?;
            (key(&original) == key(path) && content.exists()).then(|| (when, e.path(), content))
        })
        .max_by_key(|f| f.0)
        .ok_or_else(gone)?;
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).map_err(|e| explain(&e))?;
    }
    move_no_replace(&content, path).map_err(|e| explain(&e))?;
    let _ = std::fs::remove_file(info); // la nota, que ya no apunta a nada
    Ok(())
}

#[derive(Clone, Debug, Serialize)]
pub struct Trashed {
    /// Dónde está ahora, dentro de la papelera.
    pub id: PathBuf,
    pub name: String,
    pub from: PathBuf,
    pub deleted_ms: i64,
    pub size: u64,
    pub dir: bool,
}

/// Papeleras del usuario, una por disco. Las de otras cuentas ni se miran, aunque haya permiso.
pub fn own() -> Vec<PathBuf> {
    let Some(sid) = crate::winfs::own_sid() else { return vec![] };
    crate::winfs::volumes().iter().filter(|v| !v.remote).map(|v| PathBuf::from(format!(r"{}:\$Recycle.Bin\{sid}", v.letter))).filter(|p| p.is_dir()).collect()
}

/// Lo que hay en esas papeleras, lo último primero.
pub fn list(bins: &[PathBuf]) -> Vec<Trashed> {
    let mut out: Vec<Trashed> = bins.iter().filter_map(|b| std::fs::read_dir(b).ok()).flatten().flatten().filter_map(|e| {
        let file = e.file_name().to_string_lossy().into_owned();
        let id = e.path().with_file_name(format!("$R{}", file.strip_prefix("$I")?));
        let (from, when, size) = note(&std::fs::read(e.path()).ok()?)?;
        let dir = std::fs::symlink_metadata(&id).ok()?.is_dir();
        let name = from.file_name().unwrap_or(from.as_os_str()).to_string_lossy().into_owned();
        Some(Trashed { id, name, from, deleted_ms: filetime_ms(when), size, dir })
    }).collect();
    out.sort_by_key(|t| std::cmp::Reverse(t.deleted_ms));
    out
}

#[derive(Debug, Default, Serialize)]
pub struct Emptied {
    pub done: usize,
    pub bytes: u64,
    pub failed: Vec<Problem>,
    /// Han vuelto con otro nombre porque el suyo estaba ocupado.
    pub renamed: usize,
}

/// Aplica `act` a los elementos pedidos que de verdad estén en la papelera: nunca a una ruta cualquiera.
fn each(bins: &[PathBuf], ids: &[PathBuf], job: &Job, what: &str, act: impl Fn(&Trashed, &mut Emptied) -> std::io::Result<()>) -> Emptied {
    let wanted: HashSet<String> = ids.iter().map(|i| key(i)).collect();
    let list: Vec<Trashed> = list(bins).into_iter().filter(|t| wanted.contains(&key(&t.id))).collect();
    let mut out = Emptied::default();
    for (n, t) in list.iter().enumerate() {
        if job.cancelled() {
            break;
        }
        (job.progress)(what, n as u64, list.len() as u64);
        match act(t, &mut out) {
            Ok(()) => {
                // La nota, que ya no apunta a nada.
                let name = t.id.file_name().unwrap_or_default().to_string_lossy().replacen("$R", "$I", 1);
                let _ = std::fs::remove_file(t.id.with_file_name(name));
                (out.done, out.bytes) = (out.done + 1, out.bytes + t.size);
            }
            Err(e) => out.failed.push(Problem { path: t.from.clone(), why: explain(&e) }),
        }
    }
    out
}

/// Borra para siempre. Los enlaces a otras carpetas se quitan sin entrar en ellos.
pub fn erase(bins: &[PathBuf], ids: &[PathBuf], job: &Job) -> Emptied {
    each(bins, ids, job, "Borrando para siempre", |t, _| if t.dir { std::fs::remove_dir_all(&t.id) } else { remove_file(&t.id) })
}

/// Un archivo de solo lectura también se puede borrar.
fn remove_file(path: &Path) -> std::io::Result<()> {
    std::fs::remove_file(path).or_else(|e| {
        let mut p = std::fs::symlink_metadata(path)?.permissions();
        if !p.readonly() {
            return Err(e);
        }
        #[allow(clippy::permissions_set_readonly_false)] // en Windows solo quita el atributo
        p.set_readonly(false);
        std::fs::set_permissions(path, p)?;
        std::fs::remove_file(path)
    })
}

/// Devuelve cada uno a donde estaba, sin pisar lo que haya ahora.
pub fn put_back(bins: &[PathBuf], ids: &[PathBuf], job: &Job) -> Emptied {
    each(bins, ids, job, "Devolviendo a su sitio", |t, out| {
        if let Some(p) = t.from.parent() {
            std::fs::create_dir_all(p)?;
        }
        let to = free_name(&t.from, None, occupied);
        move_no_replace(&t.id, &to)?;
        out.renamed += (to != t.from) as usize;
        Ok(())
    })
}
