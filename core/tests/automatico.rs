use refile_core::auto::{ARRIVED, Auto, FINISHED, GROWING};
use refile_core::checkpoint::Store;
use refile_core::plan::{Options, build};
use refile_core::rules::defaults;
use refile_core::{Job, winfs};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

struct Lab {
    tmp: tempfile::TempDir,
    root: PathBuf,
    auto: Auto,
    now: Instant,
}

fn lab(existing: &[&str]) -> Lab {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Descargas");
    fs::create_dir(&root).unwrap();
    for f in existing {
        fs::write(root.join(f), "antes").unwrap();
    }
    let mut auto = Auto::open(tmp.path().join("auto.json"));
    auto.sync(&[root.clone()]);
    Lab { root, auto, now: Instant::now(), tmp }
}

impl Lab {
    fn names(&mut self) -> Vec<String> {
        let ready = self.auto.ready(&self.root, self.now);
        let mut v: Vec<String> = fs::read_dir(&self.root).unwrap().flatten()
            .filter(|e| winfs::identity(&e.path()).is_ok_and(|i| ready.contains(&i.index)))
            .map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }
    /// Deja pasar el tiempo de espera entre dos miradas.
    fn wait(&mut self) -> Vec<String> {
        self.names();
        self.now += GROWING + Duration::from_secs(1);
        self.names()
    }
}

#[test]
fn solo_lo_nuevo_y_terminado() {
    let mut l = lab(&["vieja.png"]);
    assert!(l.wait().is_empty(), "lo que ya había no se toca");
    fs::write(l.root.join("foto.png"), "x").unwrap();
    assert!(l.names().is_empty(), "recién llegado, aún no");
    l.now += ARRIVED / 2;
    fs::write(l.root.join("foto.png"), "sigue creciendo").unwrap();
    assert!(l.names().is_empty());
    l.now += ARRIVED + Duration::from_secs(1);
    assert!(l.names().is_empty(), "creció: puede seguir creciendo");
    l.now += GROWING;
    assert_eq!(l.names(), ["foto.png"]);
}

#[test]
fn cuanto_mas_claro_menos_espera() {
    let mut l = lab(&[]);
    // Descarga con nombre provisional: al acabar, un segundo.
    fs::write(l.root.join("a.png.crdownload"), "x").unwrap();
    l.names();
    fs::rename(l.root.join("a.png.crdownload"), l.root.join("a.png")).unwrap();
    // Tan rápida que no se vio el provisional: queda la marca del navegador.
    fs::write(l.root.join("b.png"), "x").unwrap();
    fs::write(l.root.join("b.png:Zone.Identifier"), "[ZoneTransfer]\r\nZoneId=3").unwrap();
    // Sin ninguna pista.
    fs::write(l.root.join("c.png"), "x").unwrap();
    assert!(l.names().is_empty());
    l.now += FINISHED;
    assert_eq!(l.names(), ["a.png", "b.png"]);
    l.now += ARRIVED - FINISHED;
    assert_eq!(l.names(), ["a.png", "b.png", "c.png"]);
}

#[test]
fn guardar_un_documento_no_lo_convierte_en_nuevo() {
    let mut l = lab(&["carta.docx"]);
    l.names();
    // Así guardan Word y muchos otros: archivo nuevo, y se cambia por el anterior.
    fs::write(l.root.join("w.tmp"), "nueva").unwrap();
    fs::remove_file(l.root.join("carta.docx")).unwrap();
    fs::rename(l.root.join("w.tmp"), l.root.join("carta.docx")).unwrap();
    assert!(l.wait().is_empty());
}

#[test]
fn descargas_de_los_navegadores() {
    let mut l = lab(&[]);
    // Chrome y Edge: .crdownload que al acabar cambia de nombre.
    fs::write(l.root.join("a.pdf.crdownload"), "mitad").unwrap();
    assert!(l.wait().is_empty());
    fs::rename(l.root.join("a.pdf.crdownload"), l.root.join("a.pdf")).unwrap();
    // Firefox: archivo final vacío junto a un .part.
    fs::write(l.root.join("b.pdf"), "").unwrap();
    fs::write(l.root.join("b.pdf.part"), "mitad").unwrap();
    assert_eq!(l.wait(), ["a.pdf"]);
    fs::rename(l.root.join("b.pdf.part"), l.root.join("b.pdf")).unwrap();
    assert_eq!(l.wait(), ["a.pdf", "b.pdf"]);
    // Una descarga que ya estaba a medias al activarlo también cuenta al terminar.
    let mut l = lab(&["c.zip.crdownload"]);
    fs::rename(l.root.join("c.zip.crdownload"), l.root.join("c.zip")).unwrap();
    assert_eq!(l.wait(), ["c.zip"]);
}

#[test]
fn un_archivo_abierto_espera() {
    let mut l = lab(&[]);
    let f = fs::File::create(l.root.join("a.zip")).unwrap();
    std::io::Write::write_all(&mut &f, b"escribiendo").unwrap();
    assert!(l.wait().is_empty());
    drop(f);
    assert_eq!(l.wait(), ["a.zip"]);
}

#[test]
fn mover_deshacer_y_no_volver_a_mover() {
    let mut l = lab(&["antes.zip"]);
    let store = Store::open(l.tmp.path().join("datos")).unwrap();
    let mut points = vec![];
    for name in ["uno.png", "dos.png"] {
        fs::write(l.root.join(name), name).unwrap();
        assert_eq!(l.wait(), [name]);
        let ready = l.auto.ready(&l.root, l.now);
        let job = Job { progress: &|_, _, _| {}, cancel: &Default::default() };
        let plan = build(&l.root, &defaults(), &Options { recursive: false, duplicates: false }, &job).unwrap();
        let chosen: HashSet<u32> = plan.ops.iter().filter(|o| ready.contains(&o.ident.index)).map(|o| o.id).collect();
        let r = store.apply_auto(&plan, &chosen, &job).unwrap();
        assert_eq!(r.moved, 1);
        l.auto.done(&l.root, ready);
        points.push(r.id);
    }
    assert!(l.root.join("antes.zip").exists() && !l.root.join("uno.png").exists());
    // Devolver el primero no arrastra al segundo.
    assert_eq!(store.chain(&points[0]).unwrap().len(), 1);
    let job = Job { progress: &|_, _, _| {}, cancel: &Default::default() };
    store.restore(&points[0], &job).unwrap();
    assert!(l.root.join("uno.png").exists() && !l.root.join("dos.png").exists());
    assert!(l.wait().is_empty(), "lo devuelto se queda");
    // Y se recuerda al reiniciar; lo llegado con el programa cerrado sí se atiende.
    fs::write(l.root.join("cerrado.png"), "x").unwrap();
    l.auto = Auto::open(l.tmp.path().join("auto.json"));
    l.auto.sync(&[l.root.clone()]);
    assert_eq!(l.wait(), ["cerrado.png"]);
}
