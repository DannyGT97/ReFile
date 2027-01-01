use refile_core::Job;
use refile_core::archive::{Failure, Format, Shelf, compress, open, split};
use refile_core::usage::Usage;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

fn quiet() -> Job<'static> {
    static NEVER: AtomicBool = AtomicBool::new(false);
    Job { progress: &|_, _, _| {}, cancel: &NEVER }
}
fn photo(d: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
    fn walk(d: &Path, base: &Path, out: &mut BTreeMap<String, Option<Vec<u8>>>) {
        for e in fs::read_dir(d).unwrap().flatten() {
            let rel = e.path().strip_prefix(base).unwrap().to_string_lossy().into_owned();
            if e.path().is_dir() { out.insert(rel, None); walk(&e.path(), base, out) } else { out.insert(rel, Some(fs::read(e.path()).unwrap())); }
        }
    }
    let mut m = BTreeMap::new();
    walk(d, d, &mut m);
    m
}
/// Carpeta con de todo: vacíos, ñ, muchos pequeños, uno grande y uno ya comprimido.
fn stuff(d: &Path) -> PathBuf {
    let s = d.join("Mis cosas ñ");
    fs::create_dir_all(s.join("dentro/más/vacía")).unwrap();
    for i in 0..300 {
        fs::write(s.join(format!("dentro/f{i}.txt")), format!("línea {i}\n").repeat(i)).unwrap();
    }
    let mut x = 7u32;
    let noise: Vec<u8> = (0..40 << 20).map(|_| { x = x.wrapping_mul(1664525).wrapping_add(1013904223); (x >> 24) as u8 }).collect();
    fs::write(s.join("grande.bin"), &noise).unwrap();
    fs::write(s.join("dentro/más/foto.jpg"), &noise[..99_999]).unwrap();
    s
}
fn rar() -> Option<PathBuf> {
    Some(PathBuf::from(r"C:\Program Files\WinRAR\Rar.exe")).filter(|p| p.exists())
}
fn hand_made(path: &Path, files: &[(&str, &[u8])]) {
    let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
    for (n, c) in files {
        z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(c).unwrap();
    }
    z.finish().unwrap();
}

#[test]
fn crear_y_extraer_deja_todo_igual() {
    let t = tempfile::tempdir().unwrap();
    let src = stuff(t.path());
    let before = photo(&src);
    let stamp = fs::metadata(src.join("grande.bin")).unwrap().modified().unwrap();
    for (format, name) in [(Format::Zip, "x.zip"), (Format::SevenZ, "x.7z")] {
        let made = compress(&[src.clone()], &t.path().join(name), format, &quiet()).unwrap();
        // Windows trae su propio lector: tiene que entenderlo también.
        let tar = Command::new(r"C:\Windows\System32\tar.exe").arg("-tf").arg(&made).output().unwrap();
        assert!(tar.status.success() && String::from_utf8_lossy(&tar.stdout).contains("grande.bin"), "{name}");
        let out = t.path().join(format!("fuera-{name}"));
        fs::create_dir(&out).unwrap();
        let r = open(&made, None).unwrap().extract(&[], &out, None, &quiet()).unwrap();
        assert_eq!((r.files, r.made.len()), (302, 1));
        let back = out.join("Mis cosas ñ");
        assert!(photo(&back) == before, "{name}");
        let d = fs::metadata(back.join("grande.bin")).unwrap().modified().unwrap();
        assert!(d.duration_since(stamp).unwrap_or_else(|e| e.duration()).as_secs() <= 2, "conserva la fecha");
        assert_eq!(photo(&out).len(), before.len() + 1, "sin restos provisionales");
        // Crear otra vez no pisa.
        assert!(compress(&[src.clone()], &t.path().join(name), format, &quiet()).unwrap().to_string_lossy().contains("(2)"));
    }
}

#[test]
fn rar_de_verdad() {
    let Some(exe) = rar() else { return eprintln!("sin WinRAR: no se prueba") };
    let t = tempfile::tempdir().unwrap();
    let src = stuff(t.path());
    let before = photo(&src);
    let pack = |name: &str, extra: &[&str]| {
        let ok = Command::new(&exe).current_dir(t.path()).args(["a", "-r", "-idq", "-ep1"]).args(extra).arg(name).arg(&src).status().unwrap();
        assert!(ok.success());
        t.path().join(name)
    };
    for (name, extra) in [("a.rar", &[][..]), ("solido.rar", &["-s", "-m5"]), ("viejo.rar", &["-ma4"])] {
        if name == "viejo.rar" && !Command::new(&exe).current_dir(t.path()).args(["a", "-idq", "-ma4", "p.rar", "x"]).status().is_ok_and(|s| s.code() != Some(7)) {
            continue; // este WinRAR ya no crea RAR 4
        }
        let out = t.path().join(format!("fuera-{name}"));
        fs::create_dir(&out).unwrap();
        open(&pack(name, extra), None).unwrap().extract(&[], &out, Some("todo"), &quiet()).unwrap();
        assert!(photo(&out.join("todo/Mis cosas ñ")) == before, "{name}");
    }
    // Partido en volúmenes: sirve cualquiera de las partes.
    pack("partes.rar", &["-v15m"]);
    let out = t.path().join("fuera-partes");
    fs::create_dir(&out).unwrap();
    open(&t.path().join("partes.part2.rar"), None).unwrap().extract(&[], &out, None, &quiet()).unwrap();
    assert!(photo(&out.join("Mis cosas ñ")) == before, "volúmenes");
    // Con contraseña, a la vista los nombres (-p) o no (-hp).
    for (name, how) in [("clave.rar", "-psecreta"), ("oculto.rar", "-hpsecreta")] {
        let file = pack(name, &[how]);
        let shelf = Shelf::default();
        let locked = |s: &Shelf| s.get(&file).map(|o| o.locked()).unwrap_or_else(Err);
        assert_eq!(locked(&shelf), Err(Failure::Password(false)), "{name}");
        assert_eq!(shelf.unlock(&file, "mala"), Err(Failure::Password(true)), "{name}");
        shelf.unlock(&file, "secreta").unwrap();
        let out = t.path().join(format!("fuera-{name}"));
        fs::create_dir(&out).unwrap();
        shelf.get(&file).unwrap().extract(&[], &out, None, &quiet()).unwrap();
        assert!(photo(&out.join("Mis cosas ñ")) == before, "{name}");
    }
}

#[test]
fn rutas_maliciosas_no_se_salen() {
    let t = tempfile::tempdir().unwrap();
    let file = t.path().join("malo.zip");
    hand_made(&file, &[("../fuera.txt", b"1"), ("a/../../fuera2.txt", b"2"), ("/raiz.txt", b"3"), ("C:\\Windows\\x.txt", b"4"), ("CON", b"5"), ("nul.txt", b"6"),
        ("a:flujo", b"7"), ("punto.", b"8"), ("Igual.txt", b"9"), ("igual.TXT", b"10"), ("bien/ok.txt", b"11")]);
    let out = t.path().join("sub/destino");
    fs::create_dir_all(&out).unwrap();
    let o = open(&file, None).unwrap();
    assert_eq!(o.refused, 2);
    let r = o.extract(&[], &out, None, &quiet()).unwrap();
    assert_eq!(r.files, 9);
    let got = photo(&out);
    assert!(got.keys().any(|k| k.ends_with("raiz.txt")) && got.contains_key("bien\\ok.txt") && got.contains_key("a_flujo") && got.contains_key("_CON"), "{:?}", got.keys());
    assert_eq!(got.values().flatten().count(), 9, "los que solo cambian en mayúsculas no se pisan");
    let around: Vec<_> = fs::read_dir(t.path()).unwrap().chain(fs::read_dir(t.path().join("sub")).unwrap()).flatten().map(|e| e.file_name()).collect();
    assert_eq!(around.len(), 3, "{around:?}");
}

#[test]
fn navegar_elegir_y_no_pisar() {
    let t = tempfile::tempdir().unwrap();
    let file = t.path().join("c.zip");
    hand_made(&file, &[("doc/a.txt", b"aa"), ("doc/sub/b.txt", b"bbb"), ("suelto.txt", b"s")]);
    fs::write(format!("{}:Zone.Identifier", file.display()), "[ZoneTransfer]\r\nZoneId=3").unwrap();
    let inside = file.join("doc").join("sub");
    assert_eq!(split(&inside), Some((file.clone(), PathBuf::from("doc\\sub"))));
    assert_eq!(split(t.path()), None);
    let o = open(&file, None).unwrap();
    let list: Vec<_> = o.list(Path::new("")).into_iter().map(|i| (i.name, i.dir, i.size)).collect();
    assert_eq!(list, [("suelto.txt".into(), false, 1), ("doc".into(), true, 5)]);
    assert_eq!(o.list(Path::new("doc")).len(), 2);
    assert_eq!(o.search(Path::new(""), "b txt", 10).len(), 1);
    fs::write(t.path().join("sub"), "mío").unwrap();
    let r = o.extract(&["doc\\sub".into(), "suelto.txt".into()], t.path(), None, &quiet()).unwrap();
    assert_eq!(r.files, 2);
    assert_eq!(fs::read(t.path().join("sub")).unwrap(), "mío".as_bytes());
    assert_eq!(fs::read(t.path().join("sub (2)/b.txt")).unwrap(), b"bbb");
    let mark = fs::read_to_string(format!("{}:Zone.Identifier", t.path().join("suelto.txt").display()));
    assert!(mark.unwrap().contains("ZoneId=3"), "hereda la marca de internet");
}

#[test]
fn danado_o_cancelado_no_deja_restos() {
    let t = tempfile::tempdir().unwrap();
    let src = stuff(t.path());
    for (format, name) in [(Format::Zip, "x.zip"), (Format::SevenZ, "x.7z")] {
        let made = compress(&[src.clone()], &t.path().join(name), format, &quiet()).unwrap();
        let mut b = fs::read(&made).unwrap();
        let mid = b.len() / 2;
        b[mid..mid + 64].iter_mut().for_each(|x| *x ^= 0x5A);
        fs::write(&made, &b).unwrap();
        let out = t.path().join(format!("roto-{name}"));
        fs::create_dir(&out).unwrap();
        assert!(open(&made, None).unwrap().extract(&[], &out, None, &quiet()).is_err(), "{name}");
        assert_eq!(fs::read_dir(&out).unwrap().count(), 0);
        fs::write(&made, &b[..mid]).unwrap();
        assert!(open(&made, None).is_err(), "cortado");
        // Cancelar al crear.
        let (cancel, calls) = (AtomicBool::new(false), AtomicU64::new(0));
        let stop = |_: &str, _: u64, _: u64| if calls.fetch_add(1, Ordering::Relaxed) == 5 { cancel.store(true, Ordering::Relaxed) };
        let n = fs::read_dir(t.path()).unwrap().count();
        assert!(compress(&[src.clone()], &t.path().join("nuevo.zip"), format, &Job { progress: &stop, cancel: &cancel }).is_err());
        assert_eq!(fs::read_dir(t.path()).unwrap().count(), n);
    }
}

#[test]
fn uso_del_disco() {
    let t = tempfile::tempdir().unwrap();
    let w = |p: &str, n: usize| { let p = t.path().join(p); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, vec![0; n]).unwrap(); };
    w("a/b/grande.mp4", 5000); w("a/otro.txt", 100); w("c/x.TXT", 50); w("suelto.bin", 7);
    let mut u = Usage::measure(t.path(), &quiet()).unwrap();
    let v = u.view(0).unwrap();
    assert_eq!((v.bytes, v.files), (5157, 4));
    assert_eq!(v.parts.iter().map(|p| (p.name.as_str(), p.bytes, p.id.is_some())).collect::<Vec<_>>(), [("a", 5100, true), ("c", 50, true), ("suelto.bin", 7, false)]);
    assert_eq!(v.parts[0].inner.iter().map(|p| (p.name.as_str(), p.bytes)).collect::<Vec<_>>(), [("b", 5000), ("otro.txt", 100)]);
    assert_eq!(v.parts[0].mix, [("video", 5000), ("doc", 100)]);
    assert_eq!((v.parts[0].family, v.parts[2].family), ("video", "datos"));
    assert_eq!(v.mix.iter().map(|m| m.1).sum::<u64>(), v.bytes, "las familias suman el total");
    assert_eq!(u.kinds[0].ext, "mp4");
    assert_eq!(u.kinds.iter().find(|k| k.ext == "txt").unwrap().files, 2);
    assert!(u.biggest[0].path.ends_with("grande.mp4"));
    let a = v.parts[0].id.unwrap();
    let b = u.view(a).unwrap().parts[0].id.unwrap();
    assert_eq!(u.view(b).unwrap().trail.len(), 3);
    assert_eq!(u.view(b).unwrap().path, t.path().join("a").join("b"));
    u.forget(&t.path().join("a").join("b"), 0);
    u.forget(&t.path().join("suelto.bin"), 7);
    assert_eq!((u.view(0).unwrap().bytes, u.view(0).unwrap().files), (150, 2));
    assert_eq!(u.view(0).unwrap().mix, [("doc", 150)]);
}

#[test]
fn cambiar_dentro_de_zip_y_7z() {
    use refile_core::archive::Change;
    let t = tempfile::tempdir().unwrap();
    let src = stuff(t.path());
    fs::write(t.path().join("nuevo.txt"), "recién llegado").unwrap();
    for (format, name) in [(Format::Zip, "x.zip"), (Format::SevenZ, "x.7z")] {
        let made = compress(&[src.clone()], &t.path().join(name), format, &quiet()).unwrap();
        fs::write(format!("{}:Zone.Identifier", made.display()), "ZoneId=3").unwrap();
        let original = fs::read(&made).unwrap();
        let top = PathBuf::from("Mis cosas ñ");
        let edit = |c: Change| {
            let old = open(&made, None).unwrap().edit(&c, &quiet())?;
            Ok::<_, String>(old)
        };
        let all = |n: &str| { let out = t.path().join(n); let _ = fs::remove_dir_all(&out); fs::create_dir(&out).unwrap(); open(&made, None).unwrap().extract(&[], &out, None, &quiet()).unwrap(); photo(&out) };
        let mut want = all("base");
        // Borrar uno del bloque sólido, una carpeta entera, renombrar carpeta y añadir.
        let old = edit(Change::Remove(vec![top.join("dentro/f7.txt"), top.join("dentro/más")])).unwrap();
        assert_eq!(fs::read(&old).unwrap(), original, "el anterior queda intacto");
        want.retain(|k, _| !k.ends_with("\\f7.txt") && !k.contains("\\más"));
        assert!(all("sin") == want, "{name}: borrar");
        edit(Change::Rename(top.join("dentro"), "Otra carpeta".into())).unwrap();
        want = want.into_iter().map(|(k, v)| (k.replace("\\dentro", "\\Otra carpeta"), v)).collect();
        assert!(all("ren") == want, "{name}: renombrar");
        for expected in ["nuevo.txt", "nuevo (2).txt"] {
            edit(Change::Add(vec![t.path().join("nuevo.txt")], top.clone())).unwrap();
            want.insert(format!("Mis cosas ñ\\{expected}"), Some("recién llegado".into()));
        }
        assert!(all("mas") == want, "{name}: añadir");
        assert!(fs::read_to_string(format!("{}:Zone.Identifier", made.display())).is_ok(), "conserva la marca");
        // Lo que no se puede, no cambia nada.
        let now = fs::read(&made).unwrap();
        for bad in [Change::Rename(top.join("nuevo.txt"), "GRANDE.bin".into()), Change::Rename(top.join("nuevo.txt"), "../x".into()), Change::Remove(vec![top.clone()]),
            Change::Remove(vec!["no existe".into()]), Change::Add(vec![made.clone()], PathBuf::new())] {
            assert!(edit(bad).is_err());
        }
        assert!(fs::read(&made).unwrap() == now);
        let tar = Command::new(r"C:\Windows\System32\tar.exe").arg("-tf").arg(&made).output().unwrap();
        assert!(tar.status.success(), "Windows lo sigue leyendo");
    }
    assert!(!fs::read_dir(t.path()).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with(".refile")), "sin restos");
    if let Some(exe) = rar() {
        assert!(Command::new(exe).current_dir(t.path()).args(["a", "-idq", "r.rar", "nuevo.txt"]).status().unwrap().success());
        assert!(open(&t.path().join("r.rar"), None).unwrap().edit(&Change::Remove(vec!["nuevo.txt".into()]), &quiet()).is_err());
    }
}

#[test]
fn tar_en_todas_sus_formas() {
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("datos");
    fs::create_dir_all(src.join("sub")).unwrap();
    fs::write(src.join("a.txt"), "aaa").unwrap();
    fs::write(src.join("sub/b.txt"), "b".repeat(100_000)).unwrap();
    let before = photo(&src);
    for (name, how) in [("x.tar", "-cf"), ("x.tar.gz", "-czf"), ("x.tgz", "-czf"), ("x.tar.xz", "-cJf"), ("x.tar.bz2", "-cjf"), ("x.tar.zst", "--zstd")] {
        let mut c = Command::new(r"C:\Windows\System32\tar.exe");
        c.current_dir(t.path()).arg(how);
        if how == "--zstd" { c.arg("-cf"); }
        assert!(c.args([name, "datos"]).status().unwrap().success(), "{name}");
        let file = t.path().join(name);
        assert_eq!(refile_core::archive::stem(&file), "x");
        let out = t.path().join(format!("fuera-{name}"));
        fs::create_dir(&out).unwrap();
        let o = open(&file, None).unwrap();
        assert_eq!(o.list(Path::new("datos")).len(), 2, "{name}");
        o.extract(&[], &out, None, &quiet()).unwrap();
        assert!(photo(&out.join("datos")) == before, "{name}");
        let b = fs::read(&file).unwrap();
        fs::write(&file, &b[..b.len() / 2]).unwrap();
        assert!(open(&file, None).is_err(), "{name} cortado");
    }
}

#[test]
fn repetidos_sin_tocar_proyectos() {
    use refile_core::usage::{repeated, spare};
    let t = tempfile::tempdir().unwrap();
    let w = |p: &str, c: Vec<u8>| { let p = t.path().join(p); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, c).unwrap(); };
    let a = vec![1u8; 200_000];
    let mut almost = a.clone();
    almost[199_999] = 2; // mismo tamaño y mismo principio
    w("x/foto.jpg", a.clone()); w("y/foto (1).jpg", a.clone()); w("casi.jpg", almost); w("pequeño.txt", vec![0; 10]); w("z/pequeño.txt", vec![0; 10]);
    w("proyecto/package.json", b"{}".to_vec()); w("proyecto/foto.jpg", a.clone()); w("prohibida/foto.jpg", a.clone());
    fs::hard_link(t.path().join("x/foto.jpg"), t.path().join("enlace.jpg")).unwrap();
    let r = repeated(t.path(), &[t.path().join("prohibida")], &quiet()).unwrap();
    assert_eq!((r.groups.len(), r.groups[0].paths.len(), r.skipped), (1, 2, 2), "{:?}", r.groups);
    let (keep, extra) = (t.path().join("x/foto.jpg"), t.path().join("y/foto (1).jpg"));
    spare(&keep, &[extra.clone()]).unwrap();
    assert!(spare(&keep, &[t.path().join("enlace.jpg")]).is_err());
    fs::write(&extra, "cambió").unwrap();
    assert!(spare(&keep, &[extra]).is_err());
    assert!(spare(&t.path().join("no existe"), &[keep]).is_err());
}

#[test]
fn el_uso_nota_lo_que_se_borra() {
    use refile_core::usage::Pulse;
    use std::time::{Duration, Instant};
    let t = tempfile::tempdir().unwrap();
    let w = |p: &str, n: usize| { let p = t.path().join(p); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, vec![0; n]).unwrap(); };
    w("juegos/uno/datos.pak", 900); w("juegos/dos/datos.pak", 500); w("juegos/leeme.txt", 10); w("otro/x.mp4", 7);
    let mut u = Usage::measure(t.path(), &quiet()).unwrap();
    let id = u.find(&t.path().join("juegos"));
    assert!(!u.prune(id), "sin cambios");
    fs::remove_dir_all(t.path().join("juegos/uno")).unwrap();
    w("juegos/leeme.txt", 30); w("juegos/nuevo.mp3", 5);
    assert!(u.prune(id) && !u.prune(id));
    let (v, all) = (u.view(id).unwrap(), u.view(0).unwrap());
    assert_eq!((v.bytes, v.files, all.bytes, all.files), (535, 3, 542, 4));
    assert_eq!(v.mix, [("datos", 500), ("doc", 30), ("audio", 5)]);
    assert_eq!(u.find(&t.path().join("juegos/uno/x")), id, "lo borrado lleva a su carpeta");

    // El pulso espera a que el disco se calme y no se fía de cambios que no se notarían.
    let (now, gb, s) = (Instant::now(), 1u64 << 30, Duration::from_secs(1));
    let mut p = Pulse::new(100 * gb, s * 2, now);
    assert!(!p.due(100 * gb + (1 << 20), 700 * gb, now + s * 20), "un mega entre 700 GB");
    assert!(!p.due(130 * gb, 700 * gb, now + s * 22), "está desinstalando");
    assert!(!p.due(150 * gb, 700 * gb, now + s * 24));
    assert!(p.due(150 * gb, 700 * gb, now + s * 26));
    let mut p = Pulse::new(100 * gb, s * 60, now);
    p.due(150 * gb, 700 * gb, now + s);
    assert!(!p.due(150 * gb, 700 * gb, now + s * 100) && p.due(150 * gb, 700 * gb, now + s * 301), "si medir es lento, se mide menos");
    // Con algo escribiendo sin parar nunca se calma: no se puede esperar para siempre.
    let mut p = Pulse::new(100 * gb, s, now);
    let seen: Vec<bool> = (1..20).map(|i| p.due(100 * gb + i * gb, 700 * gb, now + s * i as u32)).collect();
    assert!(!seen[5] && seen.contains(&true), "{seen:?}");
}

/// Archivos hechos con mala idea: fechas imposibles, miles de nombres iguales y nombres de dispositivo.
#[test]
fn comprimidos_hostiles() {
    let t = tempfile::tempdir().unwrap();
    let file = t.path().join("malo.tar");
    let mut b = tar::Builder::new(fs::File::create(&file).unwrap());
    let mut add = |name: &str, time: u64| {
        let mut h = tar::Header::new_gnu();
        h.set_size(1);
        h.set_mode(0o644);
        h.set_mtime(time);
        h.as_gnu_mut().unwrap().name[..name.len()].copy_from_slice(name.as_bytes());
        h.set_cksum();
        b.append(&h, &b"x"[..]).unwrap();
    };
    add("fecha", u64::MAX >> 1);
    for n in ["COM\u{b9}.txt", "conin$", "nul", "lpt1.txt", "..\\..\\fuera.txt", "a.txt:oculto", "C:\\fuera.txt"] {
        add(n, 0);
    }
    for _ in 0..30_000 {
        add("igual.txt", 0);
    }
    drop(add);
    b.finish().unwrap();
    drop(b);
    let start = std::time::Instant::now();
    let opened = open(&file, None).unwrap_or_else(|_| panic!("se tiene que poder abrir"));
    let names: Vec<String> = opened.list(std::path::Path::new("")).into_iter().map(|i| i.name).collect();
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
    assert_eq!(names.iter().filter(|n| n.starts_with("igual")).count(), 30_000);
    assert!(names.contains(&"igual (30000).txt".to_string()));
    for n in ["fecha", "_COM\u{b9}.txt", "_conin$", "_nul", "_lpt1.txt", "a.txt_oculto", "C_"] {
        assert!(names.iter().any(|x| x == n), "falta {n}");
    }
    assert!(!names.iter().any(|n| n.contains("..")));
}
