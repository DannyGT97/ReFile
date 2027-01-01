//! Dejar una carpeta como antes de ordenarla, de una vez.
use refile_core::checkpoint::Store;
use refile_core::plan::{Options, build};
use refile_core::rules::defaults;
use refile_core::Job;
use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

fn job(stop: &std::sync::atomic::AtomicBool) -> Job<'_> {
    Job { progress: &|_, _, _| {}, cancel: stop }
}

fn tidy(store: &Store, root: &Path, auto: bool) -> usize {
    let stop = Default::default();
    let plan = build(root, &defaults(), &Options { recursive: false, duplicates: false }, &job(&stop)).unwrap();
    let all: HashSet<u32> = plan.ops.iter().map(|o| o.id).collect();
    if auto { store.apply_auto(&plan, &all, &job(&stop)).unwrap().moved } else { store.apply(&plan, &all, None, &job(&stop)).unwrap().moved }
}

/// Rutas y contenido de todo lo que hay.
fn tree(root: &Path) -> BTreeSet<(PathBuf, String)> {
    let (mut all, mut pending) = (BTreeSet::new(), vec![root.to_path_buf()]);
    while let Some(d) = pending.pop() {
        for e in fs::read_dir(d).unwrap().flatten() {
            if e.path().is_dir() { pending.push(e.path()) } else { all.insert((e.path(), fs::read_to_string(e.path()).unwrap())); }
        }
    }
    all
}

#[test]
fn todo_lo_ordenado_vuelve_de_una_vez() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (t.path().join("Descargas"), t.path().join("Otra"));
    for d in [&a, &b] {
        fs::create_dir(d).unwrap();
    }
    let store = Store::open(t.path().join("datos")).unwrap();
    for i in 0..30 {
        fs::write(a.join(format!("foto {i}.png")), format!("{i}")).unwrap();
    }
    fs::write(b.join("suelta.pdf"), "b").unwrap();
    let before = tree(&a);
    assert_eq!(tidy(&store, &a, false), 30);
    for n in ["uno.zip", "dos.mp3", "tres.pdf"] {
        fs::write(a.join(n), n).unwrap();
        tidy(&store, &a, true);
    }
    tidy(&store, &b, true);
    let past = store.past();
    let mine = past.iter().find(|p| p.root == a).unwrap();
    assert_eq!((past.len(), mine.files, mine.last_files), (2, 33, 1), "una línea por carpeta");

    let stop = Default::default();
    assert_eq!(store.undo_folder(&a, true, &job(&stop)).unwrap().restored, 1);
    assert!(a.join("tres.pdf").exists() && !a.join("dos.mp3").exists(), "solo la última vez");
    // Uno borrado a mano no impide que vuelva el resto, ni se cuenta como pendiente sin decirlo.
    let gone = tree(&a).into_iter().find(|(_, x)| x == "dos.mp3").unwrap().0;
    fs::remove_file(gone).unwrap();
    let r = store.undo_folder(&a, false, &job(&stop)).unwrap();
    assert_eq!((r.restored, r.failed.len()), (31, 1));
    let now = tree(&a);
    assert!(before.is_subset(&now) && now.len() == 32, "{now:?}");
    assert!(!b.join("suelta.pdf").exists(), "las demás carpetas ni se tocan");
    let left = store.past().into_iter().find(|p| p.root == a).unwrap();
    assert_eq!((left.files, left.stuck), (1, 1));
    assert!(store.undo_folder(&t.path().join("nada"), false, &job(&stop)).is_err());
}

/// Lo que tarda con mucho. Topes holgados: avisan si algo se vuelve lento de verdad.
#[test]
fn volver_no_hace_esperar() {
    let t = tempfile::tempdir().unwrap();
    let a = t.path().join("Descargas");
    fs::create_dir(&a).unwrap();
    let store = Store::open(t.path().join("datos")).unwrap();
    for i in 0..2000 {
        fs::write(a.join(format!("foto {i}.png")), "x").unwrap();
    }
    tidy(&store, &a, false);
    for i in 0..300 {
        fs::write(a.join(format!("suelto {i}.zip")), "x").unwrap();
        tidy(&store, &a, true);
    }
    let s = Instant::now();
    let p = store.past();
    let look = s.elapsed();
    assert_eq!(p[0].files, 2300);
    let s = Instant::now();
    let r = store.undo_folder(&a, false, &Job { progress: &|_, _, _| {}, cancel: &Default::default() }).unwrap();
    println!("2.300 archivos en 301 veces: saber qué hay, {look:?}; devolverlos, {:?}", s.elapsed());
    assert_eq!((r.restored, r.failed.len()), (2300, 0));
    assert!(look.as_secs() < 3 && s.elapsed().as_secs() < 30);
}
