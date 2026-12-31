//! Mide lo que tarda en calcular el uso de un disco: `cargo run --release --example uso -- C:\`
use refile_core::{Job, usage::Usage};
fn main() {
    let root = std::env::args_os().nth(1).expect("falta la carpeta");
    let t = std::time::Instant::now();
    let u = Usage::measure(root.as_ref(), &Job { progress: &|_, _, _| {}, cancel: &Default::default() }).unwrap();
    let t2 = std::time::Instant::now();
    let v = u.view(0).unwrap();
    eprintln!("la vista tarda {:.0} ms", t2.elapsed().as_secs_f64() * 1000.0);
    println!("{:.1} s, {} archivos, {} GB, {} carpetas sin permiso", t.elapsed().as_secs_f64(), v.files, v.bytes >> 30, u.denied);
    if std::env::args().nth(2).is_some() {
        for k in u.kinds.iter().take(60) { print!("{}={}MB ", if k.ext.is_empty() { "(sin)" } else { &k.ext }, k.bytes >> 20); }
        println!();
    }
}
