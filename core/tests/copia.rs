use refile_core::Job;
use refile_core::transfer::{Clash, TransferReport, clashes, sweep, transfer};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

fn run(items: &[PathBuf], dest: &Path, moving: bool) -> TransferReport {
    transfer(items, dest, moving, Clash::Keep, &|_| Ok(()), &Job { progress: &|_, _, _| {}, cancel: &AtomicBool::new(false) }).unwrap()
}

/// Origen en TEMP y destino en `target`, que en este PC son discos distintos.
fn dirs() -> (tempfile::TempDir, tempfile::TempDir) {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap());
    fs::create_dir_all(a.path().join("cosas/dentro")).unwrap();
    for i in 0..200 {
        fs::write(a.path().join(format!("cosas/dentro/f{i}.txt")), format!("{i}").repeat(i * 7)).unwrap();
    }
    fs::write(a.path().join("cosas/vacio"), "").unwrap();
    (a, b)
}

#[test]
fn copia_todo_igual_y_no_pisa() {
    let (a, b) = dirs();
    let src = a.path().join("cosas");
    fs::write(format!("{}:Zone.Identifier", src.join("dentro/f5.txt").display()), "[ZoneTransfer]\r\nZoneId=3").unwrap();
    for name in ["cosas", "cosas (2)"] {
        let r = run(&[src.clone()], b.path(), false);
        assert_eq!((r.files, r.failed.len()), (201, 0), "{:?}", r.failed);
        for i in 0..200 {
            let rel = format!("dentro/f{i}.txt");
            assert_eq!(fs::read(src.join(&rel)).unwrap(), fs::read(b.path().join(name).join(&rel)).unwrap());
        }
        let mark = fs::read_to_string(format!("{}:Zone.Identifier", b.path().join(name).join("dentro/f5.txt").display()));
        assert!(mark.unwrap().contains("ZoneId=3"), "se conserva la marca de descargado de internet");
    }
}

#[test]
fn mover_a_otro_disco_no_borra_el_original_y_dice_cual_esta_completo() {
    let (a, b) = dirs();
    use std::os::windows::fs::OpenOptionsExt;
    fs::write(a.path().join("ocupado.txt"), "x").unwrap();
    let held = fs::OpenOptions::new().read(true).share_mode(0).open(a.path().join("ocupado.txt")).unwrap();
    let r = run(&[a.path().join("cosas"), a.path().join("ocupado.txt")], b.path(), true);
    drop(held);
    let letter = refile_core::winfs::drive_letter;
    if letter(a.path()) != letter(b.path()) {
        assert!(a.path().join("cosas/dentro/f9.txt").exists(), "el original lo retira la app, a la papelera");
        assert_eq!(r.finished, [a.path().join("cosas")]);
    }
    assert!(!r.finished.contains(&a.path().join("ocupado.txt")));
    assert!(a.path().join("ocupado.txt").exists());
}

#[test]
fn mover_en_el_mismo_disco_y_casos_raros() {
    let (a, _b) = dirs();
    let to = a.path().join("otra");
    fs::create_dir(&to).unwrap();
    fs::write(to.join("cosas"), "ya estaba").unwrap();
    let src = a.path().join("cosas");
    assert_eq!(run(&[src.clone()], &src.join("dentro"), false).failed.len(), 1, "dentro de sí misma");
    assert_eq!(run(&[src.clone()], a.path(), true).files, 0, "mismo sitio");
    assert!(src.exists());
    assert_eq!(run(&[src.clone()], &to, true).failed.len(), 0);
    assert!(!src.exists() && to.join("cosas (2)/vacio").exists());
    assert_eq!(fs::read(to.join("cosas")).unwrap(), b"ya estaba");
}

#[test]
fn cancelar_no_deja_archivos_a_medias() {
    let (a, b) = dirs();
    let big = a.path().join("grande.bin");
    fs::write(&big, vec![7u8; 64 << 20]).unwrap();
    let (cancel, calls) = (AtomicBool::new(false), AtomicU64::new(0));
    let stop = |_: &str, _: u64, _: u64| {
        if calls.fetch_add(1, Ordering::Relaxed) == 2 {
            cancel.store(true, Ordering::Relaxed);
        }
    };
    // Mover dentro del mismo disco es cambiar de nombre: no hay nada que cortar a medias. Entonces, copiar.
    let apart = a.path().components().next() != b.path().components().next();
    let r = transfer(&[big.clone()], b.path(), apart, Clash::Keep, &|_| Ok(()), &Job { progress: &stop, cancel: &cancel }).unwrap();
    assert!(r.cancelled && r.finished.is_empty() && big.exists());
    assert!(!b.path().join("grande.bin").exists());
}

/// Papelera de mentira: aparta lo que le mandan a otra carpeta del mismo disco.
fn with(items: &[PathBuf], dest: &Path, moving: bool, clash: Clash, trash: &Path) -> TransferReport {
    let away = |list: &[PathBuf]| -> Result<(), String> {
        for p in list {
            fs::rename(p, trash.join(p.file_name().unwrap())).map_err(|e| e.to_string())?;
        }
        Ok(())
    };
    transfer(items, dest, moving, clash, &away, &Job { progress: &|_, _, _| {}, cancel: &AtomicBool::new(false) }).unwrap()
}

#[test]
fn reemplazar_omitir_o_conservar() {
    for moving in [false, true] {
        for other_disk in [false, true] {
            let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap());
            let near = tempfile::tempdir().unwrap();
            let base = if other_disk { b.path() } else { near.path() };
            let write = |p: PathBuf, text: &str| { fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, text).unwrap() };
            let read = |p: PathBuf| fs::read_to_string(p).unwrap_or_default();
            for clash in [Clash::Keep, Clash::Skip, Clash::Replace] {
                let tag = format!("mover {moving}, otro disco {other_disk}, {clash:?}");
                let (src, dest, trash) = (a.path().join(format!("{clash:?}")), base.join(format!("{clash:?}")), base.join(format!("p{clash:?}")));
                fs::create_dir_all(&trash).unwrap();
                write(src.join("foto.png"), "nueva"); write(dest.join("foto.png"), "vieja");
                write(src.join("viaje/uno.txt"), "uno nuevo"); write(dest.join("viaje/uno.txt"), "uno viejo");
                write(src.join("viaje/dos.txt"), "dos"); write(dest.join("viaje/tres.txt"), "tres");
                // Una carpeta nunca reemplaza a un archivo.
                write(src.join("mixto/x"), "x"); write(dest.join("mixto"), "archivo");
                let items = [src.join("foto.png"), src.join("viaje"), src.join("mixto")];
                let c = clashes(&items, &dest);
                assert_eq!(c.iter().map(|t| (t.name.as_str(), t.dirs)).collect::<Vec<_>>(), [("foto.png", false), ("viaje", true), ("mixto", false)]);
                let r = with(&items, &dest, moving, clash, &trash);
                assert!(r.failed.is_empty(), "{tag}: {:?}", r.failed);
                assert_eq!(read(dest.join("mixto")), "archivo", "{tag}");
                assert_eq!(read(dest.join("viaje/tres.txt")), "tres", "{tag}: lo que solo estaba allí se queda");
                match clash {
                    Clash::Keep => {
                        assert_eq!((read(dest.join("foto.png")), read(dest.join("foto (2).png"))), ("vieja".into(), "nueva".into()), "{tag}");
                        assert_eq!(read(dest.join("viaje (2)/uno.txt")), "uno nuevo", "{tag}");
                        assert_eq!((r.skipped, r.replaced.len()), (0, 0));
                    }
                    Clash::Skip => {
                        assert_eq!((read(dest.join("foto.png")), read(dest.join("viaje/uno.txt")), read(dest.join("viaje/dos.txt"))), ("vieja".into(), "uno viejo".into(), "dos".into()), "{tag}");
                        assert_eq!((read(src.join("foto.png")), read(src.join("viaje/uno.txt"))), ("nueva".into(), "uno nuevo".into()), "{tag}: lo omitido no se va");
                        assert_eq!((r.skipped, r.replaced.len()), (3, 0), "{tag}");
                    }
                    Clash::Replace => {
                        assert_eq!((read(dest.join("foto.png")), read(dest.join("viaje/uno.txt")), read(dest.join("viaje/dos.txt"))), ("nueva".into(), "uno nuevo".into(), "dos".into()), "{tag}");
                        assert_eq!((read(trash.join("foto.png")), read(trash.join("uno.txt"))), ("vieja".into(), "uno viejo".into()), "{tag}: lo anterior, a la papelera");
                        assert_eq!(r.replaced.len(), 2, "{tag}");
                    }
                }
                assert!(!fs::read_dir(&dest).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with(".refile")), "{tag}: sin restos");
                // Al mover, solo desaparece la carpeta que se ha quedado vacía.
                if moving && r.finished.is_empty() && clash == Clash::Replace {
                    assert_eq!(sweep(&r.merged), [src.join("viaje")]);
                }
                if clash == Clash::Skip {
                    assert!(sweep(&r.merged).is_empty() && src.join("viaje/uno.txt").exists());
                }
            }
        }
    }
}

#[test]
fn si_no_se_puede_retirar_lo_que_habia_no_cambia_nada() {
    for near in [true, false] {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap());
        let dest = if near { a.path().join("d") } else { b.path().join("d") };
        fs::create_dir(&dest).unwrap();
        fs::write(a.path().join("x.txt"), "nuevo").unwrap();
        fs::write(dest.join("x.txt"), "viejo").unwrap();
        let no = |_: &[PathBuf]| Err("Está abierto en otro programa".to_string());
        let r = transfer(&[a.path().join("x.txt")], &dest, true, Clash::Replace, &no, &Job { progress: &|_, _, _| {}, cancel: &AtomicBool::new(false) }).unwrap();
        assert_eq!((r.failed.len(), r.made.len(), r.finished.len()), (1, 0, 0));
        assert_eq!(fs::read_to_string(dest.join("x.txt")).unwrap(), "viejo");
        assert_eq!(fs::read_to_string(a.path().join("x.txt")).unwrap(), "nuevo");
        assert_eq!(fs::read_dir(&dest).unwrap().count(), 1);
    }
}

#[test]
fn dos_con_el_mismo_nombre_a_la_vez() {
    let t = tempfile::tempdir().unwrap();
    for d in ["uno", "dos", "destino"] {
        fs::create_dir(t.path().join(d)).unwrap();
    }
    fs::write(t.path().join("uno/a.txt"), "1").unwrap();
    fs::write(t.path().join("dos/a.txt"), "2").unwrap();
    for (moving, n) in [(false, 2), (true, 4)] {
        let r = with(&[t.path().join("uno/a.txt"), t.path().join("dos/a.txt")], &t.path().join("destino"), moving, Clash::Keep, t.path());
        assert!(r.failed.is_empty(), "{:?}", r.failed);
        assert_eq!(fs::read_dir(t.path().join("destino")).unwrap().count(), n);
    }
}

/// Una imagen de disco descargada no puede marcar sus archivos: la marca se la pone la copia.
#[test]
fn lo_de_un_disco_descargado_sale_marcado() {
    use refile_core::mark;
    let (a, b) = dirs();
    let letter = refile_core::winfs::drive_letter(a.path()).unwrap();
    let image = b.path().join("disco.iso");
    fs::write(&image, "x").unwrap();
    fs::write(format!("{}:Zone.Identifier", image.display()), "[ZoneTransfer]\r\nZoneId=3").unwrap();
    let one = a.path().join("cosas/dentro/f9.txt");
    assert!(mark::of(&one).is_none());
    mark::drive(letter, Some(&image));
    let r = run(&[one.clone()], b.path(), false);
    mark::drive(letter, None);
    assert!(r.failed.is_empty(), "{:?}", r.failed);
    let to = b.path().join("f9.txt");
    assert!(String::from_utf8(mark::of(&to).unwrap()).unwrap().contains("ZoneId=3"));
    assert_eq!(fs::metadata(&to).unwrap().modified().unwrap(), fs::metadata(&one).unwrap().modified().unwrap(), "sin cambiar la fecha");
    assert!(mark::of(&one).is_none());
}
