use refile_core::Job;
use refile_core::files::{Action, History, measure, read_text, rename_many, search};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

fn lab(files: &[&str]) -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    for f in files {
        let p = t.path().join(f);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, f).unwrap();
    }
    t
}
fn names(d: &Path) -> Vec<String> {
    let mut v: Vec<_> = fs::read_dir(d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}
fn quiet() -> Job<'static> {
    static NEVER: AtomicBool = AtomicBool::new(false);
    Job { progress: &|_, _, _| {}, cancel: &NEVER }
}

#[test]
fn renombrar_en_lote_todo_o_nada_y_deshacer() {
    let t = lab(&["a", "b", "c", "otro"]);
    let d = t.path();
    let p = |n: &str| d.join(n);
    // Cadena con intercambio: a→b, b→c, c→a.
    let steps = rename_many(&[(p("a"), "b".into()), (p("b"), "c".into()), (p("c"), "a".into())]).unwrap();
    assert_eq!((fs::read(p("b")).unwrap(), fs::read(p("c")).unwrap(), fs::read(p("a")).unwrap()), (b"a".to_vec(), b"b".to_vec(), b"c".to_vec()));
    let mut h = History::default();
    h.push("renombrar", steps);
    let no = |_: &[PathBuf]| -> Result<(), String> { panic!() };
    assert!(h.step(false, no).unwrap().failed.is_empty());
    assert_eq!(fs::read(p("a")).unwrap(), b"a");
    assert!(h.step(true, no).unwrap().failed.is_empty());
    assert_eq!(fs::read(p("a")).unwrap(), b"c", "rehacer");
    h.step(false, no).unwrap();
    assert!(h.step(false, no).is_none());
    assert_eq!(names(d), ["a", "b", "c", "otro"]);
    // Errores: nada cambia.
    for bad in [vec![("a", "otro")], vec![("a", "x"), ("b", "X")], vec![("a", "x/y")], vec![("a", "x"), ("b", "")], vec![("a", "n1"), ("falta", "n2")]] {
        let list: Vec<_> = bad.iter().map(|(f, n)| (p(f), n.to_string())).collect();
        assert!(rename_many(&list).is_err(), "{bad:?}");
        assert_eq!(names(d), ["a", "b", "c", "otro"], "{bad:?}");
    }
    rename_many(&[(p("a"), "A".into())]).unwrap(); // solo mayúsculas
    assert_eq!(names(d)[0], "A");
}

#[test]
fn deshacer_no_pisa_ni_borra_lo_que_no_debe() {
    let t = lab(&["movido", "carpeta/dentro"]);
    let d = t.path();
    let mut h = History::default();
    h.push("mover", vec![Action::Move { from: d.join("movido"), to: d.join("original") }, Action::RemoveDir(d.join("carpeta"))]);
    fs::write(d.join("original"), "nuevo").unwrap();
    let r = h.step(false, |_| Ok(())).unwrap();
    assert_eq!(r.failed.len(), 2);
    assert_eq!(fs::read(d.join("original")).unwrap(), b"nuevo");
    assert!(d.join("movido").exists() && d.join("carpeta/dentro").exists());
}

#[test]
fn buscar_y_medir() {
    let t = lab(&["Factura Luz.pdf", "x/factura agua.PDF", "x/y/luz factura.txt", "x/nada.txt"]);
    let found = |q: &str| search(t.path(), q, 100, &quiet()).iter().map(|i| i.name.clone()).collect::<Vec<_>>();
    assert_eq!(found("factura luz"), ["Factura Luz.pdf", "luz factura.txt"], "las cercanas primero");
    assert_eq!(found("pdf").len(), 2);
    assert!(found("  ").is_empty());
    assert_eq!(search(t.path(), "a", 1, &quiet()).len(), 1);
    let w = measure(t.path(), &quiet());
    assert_eq!((w.files, w.folders), (4, 2));
}

#[test]
fn vista_previa_de_texto() {
    let t = lab(&[]);
    let f = t.path().join("f");
    let read = |b: &[u8]| { fs::write(&f, b).unwrap(); read_text(&f, 8).unwrap() };
    assert_eq!(read("año".as_bytes()).unwrap(), "año");
    assert_eq!(read(b"a\xF1o").unwrap(), "año", "ANSI");
    assert_eq!(read(b"\xFF\xFEa\0b\0").unwrap(), "ab");
    assert_eq!(read(b"MZ\0\0"), None);
    assert_eq!(read("1234567ñ".as_bytes()).unwrap(), "1234567", "cortado a media letra");
}

#[test]
fn papelera() {
    use refile_core::bin;
    let t = tempfile::tempdir().unwrap();
    let (trash, home) = (t.path().join("papelera"), t.path().join("casa"));
    fs::create_dir_all(&trash).unwrap();
    fs::create_dir_all(t.path().join("fuera")).unwrap();
    fs::write(t.path().join("fuera/importante.txt"), "no tocar").unwrap();
    // Como las hace Windows: el archivo ($R) y su nota ($I).
    let put = |code: &str, name: &str, day: u64| {
        let path: Vec<u16> = home.join(name).as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
        let mut b = vec![];
        b.extend(2u64.to_le_bytes());
        b.extend(7u64.to_le_bytes());
        b.extend((133_000_000_000_000_000 + day * 864_000_000_000).to_le_bytes());
        b.extend((path.len() as u32).to_le_bytes());
        b.extend(path.iter().flat_map(|c| c.to_le_bytes()));
        fs::write(trash.join(format!("$I{code}")), b).unwrap();
        trash.join(format!("$R{code}"))
    };
    fs::write(put("AAA.txt", "sub/viejo.txt", 1), "viejo").unwrap();
    fs::write(put("BBB.txt", "nuevo.txt", 2), "nuevo").unwrap();
    let folder = put("CCC", "carpeta", 3);
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("dentro"), "x").unwrap();
    let mut p = fs::metadata(folder.join("dentro")).unwrap().permissions();
    p.set_readonly(true);
    fs::set_permissions(folder.join("dentro"), p).unwrap();
    // Dentro hay un acceso a otra carpeta: borrar no debe seguirlo.
    let link = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(folder.join("puente")).arg(t.path().join("fuera")).output().unwrap();
    assert!(link.status.success());
    put("DDD.txt", "nota sin archivo", 4);

    let bins = [trash.clone()];
    let list = bin::list(&bins);
    assert_eq!(list.iter().map(|i| (i.name.as_str(), i.dir, i.size)).collect::<Vec<_>>(), [("carpeta", true, 7), ("nuevo.txt", false, 7), ("viejo.txt", false, 7)]);
    // Una ruta que no es de la papelera no se toca.
    let r = bin::erase(&bins, &[t.path().join("fuera"), t.path().join("fuera/importante.txt")], &quiet());
    assert_eq!((r.done, r.failed.len()), (0, 0));
    // Devolver crea la carpeta que falte y no pisa.
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join("nuevo.txt"), "otro").unwrap();
    let r = bin::put_back(&bins, &[list[1].id.clone(), list[2].id.clone()], &quiet());
    assert_eq!((r.done, r.renamed), (2, 1), "{:?}", r.failed);
    assert_eq!(fs::read(home.join("sub/viejo.txt")).unwrap(), b"viejo");
    assert_eq!((fs::read(home.join("nuevo.txt")).unwrap(), fs::read(home.join("nuevo (2).txt")).unwrap()), (b"otro".to_vec(), b"nuevo".to_vec()));
    let r = bin::erase(&bins, &[list[0].id.clone()], &quiet());
    assert_eq!((r.done, r.failed.len()), (1, 0), "{:?}", r.failed);
    assert!(!folder.exists() && t.path().join("fuera/importante.txt").exists());
    assert!(bin::list(&bins).is_empty());
    assert!(refile_core::winfs::own_sid().unwrap().starts_with("S-1-5-"));
}
