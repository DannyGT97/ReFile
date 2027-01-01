//! Qué discos se pueden formatear y con qué. Aquí solo se decide: formatear lo hace Windows, desde la aplicación.
//!
//! Formatear no tiene vuelta atrás y se salta todo lo demás de ReFile (papelera, puntos de restauración). Por eso
//! la regla es al revés que en el resto: ante la duda, no.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Lo que se sabe de un disco, leído de Windows en el momento.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Drive {
    pub letter: Option<char>,
    pub label: String,
    pub filesystem: String,
    pub total: u64,
    pub used: u64,
    /// Nombre que le da Windows para siempre: `\\?\Volume{…}\`. La letra puede pasar a otro disco; esto, no.
    pub volume: String,
    /// Número de serie del volumen: cambia si cambian la tarjeta del lector.
    pub serial: u32,
    pub model: String,
    /// El aparato en sí, para reconocerlo.
    pub device: String,
    pub bus: u32,
    /// Discos físicos que lo forman.
    pub disks: Vec<u32>,
    /// Lo que devuelve `GetDriveType`: 2 extraíble, 3 fijo, 4 de red, 5 óptico, 6 en memoria.
    pub kind: u32,
    /// Windows arranca de él, está en él o guarda ahí algo que necesita.
    pub system: bool,
    pub read_only: bool,
    /// Discos virtuales y similares, que solo ocupan lo que se usa. Windows no les hace un NTFS completo.
    #[serde(default)]
    pub thin: bool,
    /// Otras particiones con letra en el mismo aparato: no se tocan, y conviene decirlo.
    pub neighbours: Vec<char>,
}

const USB: u32 = 7;
/// IEEE 1394, USB, SD y MMC.
const OUTSIDE: [u32; 4] = [4, USB, 12, 13];
const GB: u64 = 1 << 30;

impl Drive {
    pub fn external(&self) -> bool {
        self.kind == 2 || OUTSIDE.contains(&self.bus)
    }

    /// Cómo lo llama la gente: su nombre o, si no tiene, la letra.
    pub fn name(&self) -> String {
        match self.letter {
            _ if !self.label.is_empty() => self.label.clone(),
            Some(l) => format!("{l}:"),
            None => "disco".into(),
        }
    }

    /// Lo que hay que escribir para confirmarlo. Con la letra dentro, no vale haberlo escrito para otro disco.
    pub fn password(&self) -> String {
        match (self.letter, self.label.is_empty()) {
            (Some(l), true) => format!("{l}:"),
            (Some(l), false) => format!("{} {l}:", self.label),
            (None, _) => self.name(),
        }
    }

    /// ¿Admite el formateo completo?
    pub fn full(&self, filesystem: &str) -> bool {
        !(self.thin && filesystem == "NTFS")
    }

    /// Sistemas de archivos que valen para su tamaño, el recomendado primero.
    pub fn choices(&self) -> Vec<&'static str> {
        let mut all = if self.external() { vec!["exFAT", "NTFS"] } else { vec!["NTFS", "exFAT"] };
        // Windows no los hace mayores (o solo las versiones más nuevas).
        if self.total <= 32 * GB && self.total >= 64 << 20 {
            all.push("FAT32");
        }
        all
    }
}

/// Lo que es de ReFile o del usuario y no puede desaparecer: carpeta y por qué importa.
pub type Keep = (PathBuf, &'static str);

/// Por qué no se puede formatear, o nada si se puede.
pub fn refuse(d: &Drive, keep: &[Keep]) -> Option<String> {
    let Some(letter) = d.letter.map(|l| l.to_ascii_uppercase()) else { return Some("No tiene letra".into()) };
    if d.system {
        return Some("Windows está en este disco o lo necesita para arrancar".into());
    }
    match d.kind {
        2 | 3 => {}
        4 => return Some("Es un disco de red".into()),
        5 => return Some("Es un CD, un DVD o una imagen de disco".into()),
        _ => return Some("Windows no dice qué clase de disco es".into()),
    }
    if d.read_only {
        return Some("Está protegido contra escritura".into());
    }
    // Sin estos datos no se podría comprobar, justo antes de empezar, que sigue siendo el mismo.
    if !d.volume.starts_with(r"\\?\Volume{") || d.total == 0 || d.device.is_empty() {
        return Some("Windows no da datos suficientes para reconocerlo con seguridad".into());
    }
    if d.disks.len() != 1 {
        return Some("Está repartido entre varios discos".into());
    }
    keep.iter().find(|(p, _)| crate::winfs::drive_letter(p) == Some(letter)).map(|(_, why)| why.to_string())
}

/// Nombre válido para el disco, ya sin espacios sobrantes.
pub fn label(text: &str, filesystem: &str) -> Result<String, String> {
    let text = text.trim();
    let ntfs = filesystem == "NTFS";
    let most = if ntfs { 32 } else { 11 };
    if text.encode_utf16().count() > most {
        return Err(format!("Con {filesystem}, el nombre puede tener {most} letras como mucho"));
    }
    let bad = if ntfs { "\\/:*?\"<>|" } else { "\\/:*?\"<>|+=;,[]." };
    if let Some(c) = text.chars().find(|c| c.is_control() || bad.contains(*c)) {
        return Err(format!("El nombre no puede llevar «{c}»"));
    }
    Ok(text.into())
}

/// Encargo para el proceso con permisos. Lleva cómo era el disco al confirmarlo: si algo no cuadra, no se hace.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Order {
    pub drive: Drive,
    pub filesystem: String,
    pub label: String,
    /// Revisa toda la superficie. Tarda mucho; el rápido solo borra el índice.
    pub full: bool,
    /// El usuario sabe que hay algo usando el disco y quiere seguir.
    pub force: bool,
}

/// ¿Es el mismo disco, y está como cuando se confirmó?
pub fn same(asked: &Drive, now: &Drive) -> bool {
    let id = |d: &Drive| (d.letter.map(|l| l.to_ascii_uppercase()), d.volume.to_lowercase(), d.serial, d.total, d.device.clone(), d.disks.clone(), d.label.clone(), d.filesystem.clone());
    id(asked) == id(now)
}

/// Última puerta antes de formatear, ya con permisos: qué se hará, o por qué no. No toca nada.
#[derive(Debug, PartialEq)]
pub enum No { Changed, Refused }

pub fn approve(order: &Order, now: Option<&Drive>, keep: &[Keep]) -> Result<(&'static str, String), No> {
    let now = now.filter(|n| same(&order.drive, n)).ok_or(No::Changed)?;
    if refuse(now, keep).is_some() {
        return Err(No::Refused);
    }
    let fs = now.choices().into_iter().find(|c| *c == order.filesystem).ok_or(No::Refused)?;
    if order.full && !now.full(fs) {
        return Err(No::Refused);
    }
    Ok((fs, label(&order.label, fs).map_err(|_| No::Refused)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usb() -> Drive {
        Drive { letter: Some('F'), label: "FOTOS".into(), filesystem: "exFAT".into(), total: 64 * GB, used: GB, volume: r"\\?\Volume{1}\".into(), serial: 7, model: "Un USB".into(), device: "Un USB|123".into(), bus: USB, disks: vec![3], kind: 2, ..Default::default() }
    }

    #[test]
    fn solo_lo_que_se_reconoce_y_no_hace_falta() {
        assert_eq!(refuse(&usb(), &[]), None);
        let inside = Drive { bus: 17, kind: 3, ..usb() };
        assert_eq!(refuse(&inside, &[]), None, "los internos también valen");
        assert!(!inside.external() && usb().external() && Drive { kind: 3, ..usb() }.external(), "un disco duro por USB es externo");
        for (bad, why) in [
            (Drive { system: true, ..usb() }, "sistema"), (Drive { kind: 4, ..usb() }, "red"), (Drive { kind: 5, ..usb() }, "óptico"), (Drive { kind: 0, ..usb() }, "sin clase"),
            (Drive { read_only: true, ..usb() }, "solo lectura"), (Drive { volume: String::new(), ..usb() }, "sin volumen"), (Drive { total: 0, ..usb() }, "sin tamaño"),
            (Drive { device: String::new(), ..usb() }, "sin aparato"), (Drive { disks: vec![], ..usb() }, "sin disco"), (Drive { disks: vec![1, 2], ..usb() }, "varios discos"), (Drive { letter: None, ..usb() }, "sin letra"),
            (Drive::default(), "no se sabe nada"),
        ] {
            assert!(refuse(&bad, &[]).is_some(), "{why}");
        }
        let keep: [Keep; 2] = [(r"D:\ReFile-copias".into(), "copias"), (r"f:\Mis cosas".into(), "documentos")];
        assert_eq!(refuse(&usb(), &keep).as_deref(), Some("documentos"));
        assert_eq!(refuse(&Drive { letter: Some('g'), ..usb() }, &keep), None);
    }

    #[test]
    fn otro_disco_no_cuela() {
        assert!(same(&usb(), &Drive { used: 0, letter: Some('f'), ..usb() }), "escribir en él no lo cambia");
        for (other, what) in [
            (Drive { letter: Some('G'), ..usb() }, "letra"), (Drive { serial: 8, ..usb() }, "tarjeta"), (Drive { volume: r"\\?\Volume{2}\".into(), ..usb() }, "volumen"), (Drive { total: 1, ..usb() }, "tamaño"),
            (Drive { device: "Otro|9".into(), ..usb() }, "aparato"), (Drive { disks: vec![4], ..usb() }, "número"), (Drive { label: "OTRO".into(), ..usb() }, "nombre"),
        ] {
            assert!(!same(&usb(), &other), "{what}");
        }
    }

    #[test]
    fn la_ultima_puerta() {
        let order = |drive: Drive, fs: &str, label: &str| Order { drive, filesystem: fs.into(), label: label.into(), full: false, force: false };
        assert_eq!(approve(&order(usb(), "exFAT", "NUEVO"), Some(&usb()), &[]), Ok(("exFAT", "NUEVO".into())));
        assert_eq!(approve(&order(usb(), "exFAT", ""), None, &[]), Err(No::Changed), "ya no está");
        assert_eq!(approve(&order(usb(), "exFAT", ""), Some(&Drive { serial: 1, ..usb() }), &[]), Err(No::Changed), "otra tarjeta");
        // Un encargo escrito a mano para el disco de Windows, con todos sus datos bien puestos.
        let windows = Drive { letter: Some('C'), system: true, kind: 3, bus: 17, ..usb() };
        assert_eq!(approve(&order(windows.clone(), "NTFS", ""), Some(&windows), &[]), Err(No::Refused));
        // Y diciendo que no es de Windows: manda lo que se lee ahora, no lo que diga el encargo.
        assert_eq!(approve(&order(Drive { system: false, ..windows.clone() }, "NTFS", ""), Some(&windows), &[]), Err(No::Refused));
        assert_eq!(approve(&order(usb(), "exFAT", ""), Some(&usb()), &[(r"F:\Mis cosas".into(), "x")]), Err(No::Refused));
        assert_eq!(approve(&order(usb(), "FAT32", ""), Some(&usb()), &[]), Err(No::Refused), "no cabe en FAT32");
        let thin = Drive { thin: true, ..usb() };
        let whole = |fs: &str| approve(&Order { full: true, ..order(thin.clone(), fs, "") }, Some(&thin), &[]).is_ok();
        assert!(!whole("NTFS") && whole("exFAT"), "el completo que Windows no hace");
        assert_eq!(approve(&order(usb(), "exFAT", "un nombre larguísimo"), Some(&usb()), &[]), Err(No::Refused));
    }

    #[test]
    fn nombres_y_sistemas() {
        assert_eq!(label("  Mis fotos ", "NTFS").unwrap(), "Mis fotos");
        assert!(label("doce letras!", "exFAT").is_err() && label("doce letras!", "NTFS").is_ok());
        assert!(label("a:b", "NTFS").is_err() && label("a.b", "FAT32").is_err() && label("a.b", "NTFS").is_ok() && label("a\nb", "NTFS").is_err());
        assert_eq!(label("", "NTFS").unwrap(), "");
        assert_eq!(usb().choices(), ["exFAT", "NTFS"]);
        assert_eq!(Drive { total: 16 * GB, ..usb() }.choices(), ["exFAT", "NTFS", "FAT32"]);
        assert_eq!(Drive { kind: 3, bus: 17, ..usb() }.choices()[0], "NTFS");
        assert_eq!((usb().password(), Drive { label: String::new(), ..usb() }.password()), ("FOTOS F:".into(), "F:".into()));
    }
}
