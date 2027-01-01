//! Lo que de verdad importa: que no se pierda ni un archivo, pase lo que pase.

use refile_core::checkpoint::{Status, Store};
use refile_core::guard::Guard;
use refile_core::plan::{Kind, Options, Plan, build};
use refile_core::rules::{Action, Rule, defaults};
use refile_core::{Job, winfs};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

struct Lab {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    other: PathBuf,
    store: Store,
    cancel: AtomicBool,
}

fn lab(files: &[(&str, &str)]) -> Lab {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Descargas");
    let other = tmp.path().join("otro");
    fs::create_dir_all(&root).unwrap();
    fs::create_dir_all(&other).unwrap();
    for (n, c) in files {
        let p = root.join(n);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, c).unwrap();
    }
    let store = Store::open(tmp.path().join("datos")).unwrap();
    Lab { root, other, store, cancel: AtomicBool::new(false), _tmp: tmp }
}

impl Lab {
    fn job(&self) -> Job<'_> {
        Job { progress: &|_, _, _| {}, cancel: &self.cancel }
    }
    fn plan(&self, recursive: bool) -> Plan {
        build(&self.root, &defaults(), &Options { recursive, duplicates: true }, &self.job()).unwrap()
    }
    fn apply(&self, plan: &Plan, backup: bool) -> refile_core::checkpoint::ApplyReport {
        let all: HashSet<u32> = plan.ops.iter().map(|o| o.id).collect();
        let r = self.store.apply(plan, &all, backup.then_some(self.other.as_path()), &self.job()).unwrap();
        assert!(r.missing.is_empty(), "perdidos: {:?}", r.missing);
        r
    }
    /// Todas las rutas (carpetas incluidas) con su contenido.
    fn photo(&self) -> BTreeMap<String, Option<Vec<u8>>> {
        fn walk(d: &Path, base: &Path, out: &mut BTreeMap<String, Option<Vec<u8>>>) {
            for e in fs::read_dir(d).unwrap().flatten() {
                let rel = e.path().strip_prefix(base).unwrap().to_string_lossy().into_owned();
                if e.path().is_dir() {
                    out.insert(rel, None);
                    walk(&e.path(), base, out);
                } else {
                    out.insert(rel, Some(fs::read(e.path()).unwrap()));
                }
            }
        }
        let mut m = BTreeMap::new();
        walk(&self.root, &self.root, &mut m);
        m
    }
}

const MESS: &[(&str, &str)] = &[
    ("informe.pdf", "pdf"), ("foto.jpg", "la foto"), ("foto (1).jpg", "la foto"), ("Captura 1.png", "cap"), ("setup.exe", "MZ"),
    ("raro.qqq", "?"), ("a.zip", "zip"), ("Carpeta/dentro.pdf", "d"), ("Proyecto/package.json", "{}"), ("Proyecto/logo.png", "logo"),
    ("web.html", "h"), ("web_files/x.png", "x"), ("medio.crdownload", "..."), ("acceso.lnk", "l"), ("ñandú 日本 €.pdf", "u"),
];

#[test]
fn ordenar_y_volver_deja_todo_identico() {
    for (recursive, backup) in [(false, false), (true, false), (false, true), (true, true)] {
        let l = lab(MESS);
        let before = l.photo();
        let plan = l.plan(recursive);
        let r = l.apply(&plan, backup);
        assert!(r.skipped.is_empty(), "{:?}", r.skipped);
        assert_eq!(r.moved, plan.ops.len());
        assert_ne!(l.photo(), before);
        assert!(l.root.join("Proyecto/logo.png").exists(), "los proyectos no se desmontan");
        assert!(l.root.join("web.html").exists() && l.root.join("web_files/x.png").exists() || recursive);
        assert!(l.root.join("raro.qqq").exists() && l.root.join("acceso.lnk").exists() && l.root.join("medio.crdownload").exists());
        let back = l.store.restore(&r.id, &l.job()).unwrap();
        assert!(back.failed.is_empty() && back.renamed.is_empty(), "{back:?}");
        assert_eq!(l.photo(), before, "recursivo={recursive} copia={backup}");
        assert_eq!(l.store.list()[0].status, Status::Restored);
    }
}

#[test]
fn los_repetidos_van_a_cuarentena_y_se_queda_uno() {
    let l = lab(&[("foto.jpg", "igual"), ("foto (1).jpg", "igual"), ("otra.jpg", "distt")]);
    let plan = l.plan(false);
    let q: Vec<_> = plan.ops.iter().filter(|o| o.kind == Kind::Quarantine).collect();
    assert_eq!(q.len(), 1);
    let r = l.apply(&plan, false);
    let cp = l.store.load(&r.id).unwrap();
    assert_eq!(fs::read(cp.quarantine.join(&q[0].from)).unwrap(), b"igual");
}

#[test]
fn nunca_sobrescribe_en_destino() {
    let l = lab(&[("a.zip", "nuevo"), ("Comprimidos/a.zip", "viejo")]);
    let plan = l.plan(false);
    assert_eq!(plan.ops[0].to, Path::new("Comprimidos").join("a (2).zip"));
    // Y si el hueco se ocupa entre la propuesta y el momento de mover, no se toca.
    fs::write(l.root.join("Comprimidos/a (2).zip"), "intruso").unwrap();
    let r = l.apply(&plan, false);
    assert_eq!((r.moved, r.skipped.len()), (0, 1));
    assert_eq!(fs::read(l.root.join("a.zip")).unwrap(), b"nuevo");
    assert_eq!(fs::read(l.root.join("Comprimidos/a (2).zip")).unwrap(), b"intruso");
}

#[test]
fn al_volver_no_pisa_un_archivo_nuevo_con_el_mismo_nombre() {
    let l = lab(&[("a.zip", "original")]);
    let r = l.apply(&l.plan(false), false);
    fs::write(l.root.join("a.zip"), "nuevo").unwrap();
    let back = l.store.restore(&r.id, &l.job()).unwrap();
    assert_eq!((back.restored, back.renamed.len()), (1, 1));
    assert_eq!(fs::read(l.root.join("a.zip")).unwrap(), b"nuevo");
    assert_eq!(fs::read(l.root.join("a (restaurado).zip")).unwrap(), b"original");
}

#[test]
fn conserva_los_cambios_hechos_despues_y_los_archivos_nuevos() {
    let l = lab(&[("t.txt", "v1"), ("b.zip", "b")]);
    let r = l.apply(&l.plan(false), false);
    let moved = l.root.join("Documentos/Textos/t.txt");
    // Como Word: escribe otro archivo y lo pone encima, así que cambia la identidad.
    fs::write(l.root.join("tmpfile"), "v2").unwrap();
    fs::rename(l.root.join("tmpfile"), &moved).unwrap();
    fs::write(l.root.join("Comprimidos/mio.zip"), "posterior").unwrap();
    let back = l.store.restore(&r.id, &l.job()).unwrap();
    assert!(back.failed.is_empty());
    assert_eq!(fs::read(l.root.join("t.txt")).unwrap(), b"v2");
    assert_eq!(fs::read(l.root.join("Comprimidos/mio.zip")).unwrap(), b"posterior");
    assert!(!l.root.join("Documentos").exists());
}

#[test]
fn archivo_abierto_o_cambiado_se_salta() {
    let l = lab(&[("a.zip", "a"), ("b.zip", "b"), ("c.zip", "c")]);
    let plan = l.plan(false);
    let held = fs::OpenOptions::new().read(true).share_mode(1).open(l.root.join("a.zip")).unwrap();
    fs::write(l.root.join("b.zip"), "b cambiado").unwrap();
    let r = l.apply(&plan, false);
    drop(held);
    assert_eq!((r.moved, r.skipped.len()), (1, 2), "{:?}", r.skipped);
    assert!(l.root.join("a.zip").exists() && l.root.join("b.zip").exists());
}

#[test]
fn borrado_despues_se_recupera_de_la_copia() {
    let l = lab(&[("a.zip", "valioso"), ("b.zip", "b")]);
    let con = l.apply(&l.plan(false), true);
    fs::remove_file(l.root.join("Comprimidos/a.zip")).unwrap();
    let back = l.store.restore(&con.id, &l.job()).unwrap();
    assert_eq!((back.restored, back.from_backup, back.failed.len()), (2, 1, 0));
    assert_eq!(fs::read(l.root.join("a.zip")).unwrap(), b"valioso");

    // Sin copia se avisa, y se puede reintentar cuando el archivo reaparezca.
    let sin = l.apply(&l.plan(false), false);
    let away = l.other.join("fuera.zip");
    fs::rename(l.root.join("Comprimidos/a.zip"), &away).unwrap();
    assert_eq!(l.store.restore(&sin.id, &l.job()).unwrap().failed.len(), 1);
    assert_eq!(l.store.list()[0].status, Status::PartlyRestored);
    fs::create_dir_all(l.root.join("Comprimidos")).unwrap();
    fs::rename(&away, l.root.join("Comprimidos/a.zip")).unwrap();
    assert!(l.store.restore(&sin.id, &l.job()).unwrap().failed.is_empty());
    assert_eq!(l.store.list()[0].status, Status::Restored);
}

#[test]
fn volver_a_un_punto_antiguo_deshace_tambien_los_posteriores() {
    let l = lab(&[("a.zip", "a"), ("b.pdf", "b")]);
    let before = l.photo();
    let first = l.apply(&l.plan(false), false);
    fs::write(l.root.join("c.zip"), "c").unwrap();
    let rules = [Rule {
        name: "todo".into(), enabled: true, extensions: vec!["zip".into()], name_contains: vec![], min_age_days: None,
        min_size_mb: None, action: Action::Move { folder: "Otro".into() },
    }];
    let second = build(&l.root, &rules, &Options { recursive: true, duplicates: false }, &l.job()).unwrap();
    assert_eq!(second.ops.len(), 2);
    l.apply(&second, false);
    assert_eq!(l.store.chain(&first.id).unwrap().len(), 2);
    assert!(l.store.restore(&first.id, &l.job()).unwrap().failed.is_empty());
    let mut after = l.photo();
    assert_eq!(after.remove("c.zip"), Some(Some(b"c".to_vec())));
    assert_eq!(after, before);
}

/// Corte de luz en cualquier punto: se trunca el registro byte a byte y se restaura.
#[test]
fn sobrevive_a_un_corte_en_cualquier_momento() {
    let l = lab(&[("a.zip", "a"), ("b.pdf", "b"), ("c.png", "c")]);
    let before = l.photo();
    let plan = l.plan(false);
    for cut in 0.. {
        let r = l.apply(&plan, false);
        let log = l._tmp.path().join("datos/puntos").join(&r.id).join("registro.jsonl");
        let full = fs::read(&log).unwrap();
        // `moving` se fuerza a disco antes del primer movimiento, así que nunca puede faltar.
        let start = full.windows(8).position(|w| w == b"\"moving\"").unwrap() + 10;
        if start + cut > full.len() {
            break;
        }
        fs::write(&log, &full[..start + cut]).unwrap();
        let back = l.store.restore(&r.id, &l.job()).unwrap();
        assert!(back.failed.is_empty(), "corte {cut}: {back:?}");
        let mut now = l.photo();
        // Una carpeta vacía cuya creación no llegó a anotarse es lo único que puede sobrar.
        now.retain(|k, v| v.is_some() || before.contains_key(k));
        assert_eq!(now, before, "corte {cut}");
    }
}

#[test]
fn cancelar_a_mitad_se_puede_deshacer() {
    let files: Vec<(String, String)> = (0..100).map(|i| (format!("f{i}.zip"), format!("c{i}"))).collect();
    let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    for backup in [false, true] {
        let l = lab(&refs);
        let before = l.photo();
        let plan = l.plan(false);
        let calls = AtomicU64::new(0);
        let all = plan.ops.iter().map(|o| o.id).collect();
        let stop = |_: &str, _: u64, _: u64| {
            if calls.fetch_add(1, Ordering::Relaxed) == 3 {
                l.cancel.store(true, Ordering::Relaxed);
            }
        };
        let r = l.store.apply(&plan, &all, backup.then_some(l.other.as_path()), &Job { progress: &stop, cancel: &l.cancel }).unwrap();
        assert!(r.cancelled && r.moved < 100);
        if backup {
            assert_eq!(l.photo(), before, "cancelar durante la copia no mueve nada");
        }
        l.cancel.store(false, Ordering::Relaxed);
        l.store.restore(&r.id, &l.job()).unwrap();
        assert_eq!(l.photo(), before);
    }
}

#[test]
fn si_la_copia_falla_no_se_mueve_nada() {
    let l = lab(&[("a.zip", "a")]);
    let before = l.photo();
    let file = l.other.join("soy-un-archivo");
    fs::write(&file, "").unwrap();
    let plan = l.plan(false);
    assert!(l.store.apply(&plan, &HashSet::from([0]), Some(&file), &l.job()).is_err());
    assert_eq!(l.photo(), before);
    assert_eq!(l.store.list()[0].status, Status::Untouched);
}

#[test]
fn rutas_largas() {
    let deep = format!("{}/{}/{}/informe.pdf", "a".repeat(100), "b".repeat(100), "c".repeat(100));
    let l = lab(&[(&deep, "x")]);
    let before = l.photo();
    let r = l.apply(&l.plan(true), true);
    assert_eq!(r.moved, 1);
    l.store.restore(&r.id, &l.job()).unwrap();
    assert_eq!(l.photo(), before);
}

#[test]
fn reglas_peligrosas_se_rechazan() {
    let rule = |folder: &str, ext: &str| Rule {
        name: "r".into(), enabled: true, extensions: vec![ext.into()], name_contains: vec![], min_age_days: None, min_size_mb: None,
        action: Action::Move { folder: folder.into() },
    };
    for bad in ["../fuera", "C:/Windows", "a/../../b", "", "CON", "com1.txt", "fin.", "a|b"] {
        assert!(rule(bad, "txt").check().is_err(), "{bad}");
    }
    assert!(rule("bien", "").check().is_err(), "sin condiciones");
    let mut ok = rule(r"\Docs\{año}\", "*.TXT");
    ok.check().unwrap();
    assert_eq!(ok.extensions, ["txt"]);
    for mut r in defaults() {
        r.check().unwrap();
    }
}

#[test]
fn se_niega_a_tocar_sistema_y_proyectos() {
    let g = Guard::system(Path::new(r"C:\datos-ordena"));
    let home = PathBuf::from(std::env::var("USERPROFILE").unwrap());
    for p in [r"C:\", r"C:\Windows", r"c:/windows/System32", r"C:\Program Files", r"\\servidor\x", "relativa"] {
        assert!(g.refuse(Path::new(p)).is_some(), "{p}");
    }
    assert!(g.refuse(&home).is_some() && g.refuse(&home.join("AppData/Roaming")).is_some());

    let l = lab(&[("p/.git/HEAD", "x"), ("p/sub/a.txt", "x"), ("limpia/a.txt", "x")]);
    let open = Guard { trees: vec![], exact: vec![], inboxes: vec![] };
    assert!(open.refuse(&l.root.join("p/sub")).unwrap().contains("proyecto"));
    assert_eq!(open.refuse(&l.root.join("limpia")), None);
    let inbox = Guard { trees: vec![], exact: vec![], inboxes: vec![l.root.join("p/sub")] };
    assert!(inbox.refuse(&l.root.join("p/sub")).is_none());
}

#[test]
fn mover_no_reemplaza() {
    let l = lab(&[("a", "1"), ("b", "2")]);
    assert!(winfs::move_no_replace(&l.root.join("a"), &l.root.join("b")).is_err());
    assert_eq!(fs::read(l.root.join("b")).unwrap(), b"2");
}

#[test]
fn diez_mil_archivos() {
    let files: Vec<(String, String)> = (0..10_000).map(|i| (format!("f{i}.zip"), i.to_string())).collect();
    let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let l = lab(&refs);
    let before = l.photo();
    let t = std::time::Instant::now();
    let plan = l.plan(false);
    let t1 = t.elapsed();
    let r = l.apply(&plan, false);
    let t2 = t.elapsed();
    l.store.restore(&r.id, &l.job()).unwrap();
    println!("proponer {t1:?}, mover {:?}, volver {:?}", t2 - t1, t.elapsed() - t2);
    assert_eq!(l.photo(), before);
}

/// Datos y carpeta en volúmenes distintos: cuarentena en la raíz del disco y copia en otro disco.
/// Si TEMP y `target` están en el mismo disco comprueba lo mismo sin cruzar.
#[test]
fn entre_discos_distintos() {
    let near = tempfile::tempdir().unwrap();
    let far = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = far.path().join("Descargas");
    fs::create_dir(&root).unwrap();
    for (n, c) in [("a.jpg", "igual"), ("b.jpg", "igual"), ("c.pdf", "c")] {
        fs::write(root.join(n), c).unwrap();
    }
    let base = lab(&[]);
    let l = Lab { root, other: near.path().join("copia"), store: Store::open(near.path().join("datos")).unwrap(), cancel: AtomicBool::new(false), _tmp: base._tmp };
    let before = l.photo();
    let r = l.apply(&l.plan(false), true);
    assert_eq!((r.moved, r.skipped.len()), (3, 0));
    let cp = l.store.load(&r.id).unwrap();
    assert!(cp.quarantine.join("b.jpg").exists() || cp.quarantine.join("a.jpg").exists());
    assert_eq!(fs::read(cp.backup.unwrap().join("c.pdf")).unwrap(), b"c");
    assert!(l.store.restore(&r.id, &l.job()).unwrap().failed.is_empty());
    assert_eq!(l.photo(), before);
    assert!(!cp.quarantine.exists());
}

#[test]
fn vaciar_la_cuarentena_y_la_copia() {
    use refile_core::checkpoint::Kept;
    let l = lab(&[("a.jpg", "igual"), ("b.jpg", "igual"), ("c.pdf", "c")]);
    let before = l.photo();
    let bin = l.other.join("papelera");
    fs::create_dir(&bin).unwrap();
    let recycle = |v: &[PathBuf]| { v.iter().for_each(|p| fs::rename(p, bin.join(p.file_name().unwrap())).unwrap()); Ok(()) };

    let r = l.apply(&l.plan(false), false);
    let q = l.store.load(&r.id).unwrap().quarantine;
    assert_eq!((l.store.list()[0].quarantine_files, l.store.list()[0].quarantine_size), (1, 5));
    assert!(l.store.discard(&r.id, Kept::Quarantine, |_| Err("no".into())).is_err());
    assert_eq!(l.store.list()[0].quarantine_files, 1, "si la papelera falla no se pierde nada");
    l.store.discard(&r.id, Kept::Quarantine, recycle).unwrap();
    assert!(!q.exists());
    assert_eq!(l.store.list()[0].quarantine_files, 0);
    let back = l.store.restore(&r.id, &l.job()).unwrap();
    assert_eq!((back.restored, back.failed.len()), (2, 1));
    assert!(back.failed[0].why.contains("papelera"));
    // Recuperado de la papelera (vuelve a la cuarentena), se puede terminar de restaurar.
    let name = fs::read_dir(&bin).unwrap().next().unwrap().unwrap().file_name();
    fs::create_dir_all(&q).unwrap();
    fs::rename(bin.join(&name), q.join(&name)).unwrap();
    assert!(l.store.restore(&r.id, &l.job()).unwrap().failed.is_empty());
    assert_eq!(l.photo(), before);

    // Con copia, vaciar la cuarentena no impide volver.
    let r = l.apply(&l.plan(false), true);
    l.store.discard(&r.id, Kept::Quarantine, recycle).unwrap();
    assert!(l.store.restore(&r.id, &l.job()).unwrap().failed.is_empty());
    assert_eq!(l.photo(), before);
    l.store.discard(&r.id, Kept::Backup, recycle).unwrap();
    assert_eq!(l.store.list()[0].backup_size, 0);
    assert!(l.other.join("ReFile-copias").exists());
}

#[test]
fn un_plan_manipulado_no_vacia_otra_carpeta() {
    use refile_core::checkpoint::Kept;
    let l = lab(&[("a.jpg", "igual"), ("b.jpg", "igual")]);
    let r = l.apply(&l.plan(false), true);
    let file = l._tmp.path().join("datos/puntos").join(&r.id).join("plan.json");
    let mut cp = l.store.load(&r.id).unwrap();
    let victim = l.other.join(&r.id);
    fs::create_dir_all(&victim).unwrap();
    cp.quarantine = victim.clone();
    cp.backup = Some(victim.join("archivos"));
    fs::write(&file, serde_json::to_vec(&cp).unwrap()).unwrap();
    for what in [Kept::Quarantine, Kept::Backup] {
        assert!(l.store.discard(&r.id, what, |_| panic!("no debía llegar aquí")).is_err());
    }
}

#[test]
fn cada_carpeta_usa_sus_reglas() {
    use refile_core::rules::RuleBook;
    let (down, desk) = (PathBuf::from(r"C:\U\Descargas"), PathBuf::from(r"C:\U\Escritorio"));
    let mut book = RuleBook::new([down.clone(), desk.clone()], vec![]);
    book.folders[1].rules.truncate(1);
    assert_eq!((book.for_root(&down).0.len(), book.for_root(Path::new("c:/u/ESCRITORIO/")).0.len()), (defaults().len(), 1));
    assert_eq!(book.for_root(&down.join("dentro")), (&[][..], false), "las subcarpetas no las heredan");
    let json = serde_json::to_vec(&book).unwrap();
    assert_eq!(RuleBook::parse(&json, []).unwrap(), book);
    // Archivo de la versión anterior: una lista suelta.
    let old = serde_json::to_vec(&defaults()[..3]).unwrap();
    let migrated = RuleBook::parse(&old, [down.clone()]).unwrap();
    assert_eq!((migrated.others.len(), migrated.for_root(&down).0.len()), (3, defaults().len()));
    assert!(RuleBook::parse(b"{roto", []).is_err());
    book.check().unwrap();
    book.folders[1].path = down;
    assert!(book.check().is_err(), "la misma carpeta dos veces");
}

/// El programa se llamó Ordena: las carpetas que creó entonces siguen siendo nuestras.
#[test]
fn las_carpetas_con_el_nombre_antiguo_no_se_tocan() {
    let l = lab(&[]);
    for n in ["Ordena-copias", ".ordena-cuarentena", "ReFile-backups", "ReFile-copias", ".refile-cuarentena"] {
        let d = l.root.join(n).join("20260101-000000-000");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("foto.png"), "x").unwrap();
        assert!(Guard::system(Path::new(r"C:\datos-refile")).refuse(&d).is_some(), "{n}");
    }
    let plan = l.plan(true);
    assert!(plan.ops.is_empty(), "{:?}", plan.ops);
}

/// Cambiar la regla de «Imágenes/{año}» a «Imágenes» deja vacía la carpeta del año: se quita, y al volver atrás está.
#[test]
fn las_carpetas_que_quedan_vacias_se_quitan_y_vuelven() {
    let l = lab(&[
        ("Imágenes/2026/a.png", "a"), ("Imágenes/2026/b.png", "b"), ("Viejo/dentro/mas/c.png", "c"),
        ("Mezcla/d.png", "d"), ("Mezcla/se queda.qqq", "q"), ("Oculta/e.png", "e"), ("Oculta/desktop.ini", "x"),
    ]);
    fs::create_dir_all(l.root.join("Vacía de antes")).unwrap();
    fs::create_dir_all(l.root.join("Viejo/otra vacía")).unwrap();
    refile_core::winfs::hide(&l.root.join("Oculta/desktop.ini"));
    let before = l.photo();
    let mut rules = defaults();
    for r in rules.iter_mut().filter(|r| r.extensions.iter().any(|e| e == "png")) {
        r.action = refile_core::rules::Action::Move { folder: "Imágenes".into() };
    }
    let plan = build(&l.root, &rules, &Options { recursive: true, duplicates: true }, &l.job()).unwrap();
    let r = l.apply(&plan, false);
    assert_eq!(r.moved, 5, "{:?}", r.skipped);
    for gone in ["Imágenes/2026", "Viejo/dentro/mas", "Viejo/dentro"] {
        assert!(!l.root.join(gone).exists(), "{gone}");
    }
    // Ni las que tienen algo, aunque esté oculto, ni las que ya estaban vacías, ni la que se ordena.
    for stays in ["Imágenes/a.png", "Viejo/otra vacía", "Mezcla/se queda.qqq", "Oculta/desktop.ini", "Vacía de antes"] {
        assert!(l.root.join(stays).exists(), "{stays}");
    }
    assert_eq!(r.emptied.len(), 3, "{:?}", r.emptied);
    let back = l.store.restore(&r.id, &l.job()).unwrap();
    assert!(back.failed.is_empty() && back.renamed.is_empty());
    assert_eq!(l.photo(), before, "todo igual, también las carpetas");
}

/// La carpeta que se ordena no se quita aunque se quede sin nada, ni se toca lo de fuera.
#[test]
fn nunca_se_quita_la_carpeta_que_se_ordena() {
    let l = lab(&[("solo.png", "s")]);
    let mut rules = defaults();
    for r in rules.iter_mut() {
        r.action = refile_core::rules::Action::Quarantine;
    }
    let plan = build(&l.root, &rules, &Options { recursive: true, duplicates: true }, &l.job()).unwrap();
    let r = l.apply(&plan, false);
    assert!(r.moved == 1 && l.root.is_dir() && r.emptied.is_empty(), "{:?}", r.emptied);
}
