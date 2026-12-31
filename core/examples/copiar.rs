//! Mide el motor de copia: `cargo run --release --example copiar -- <origen> <carpeta destino>`
use refile_core::{Job, transfer::{Clash, transfer}};
fn main() {
    let a: Vec<std::path::PathBuf> = std::env::args_os().skip(1).map(Into::into).collect();
    let t = std::time::Instant::now();
    let r = transfer(&a[..1], &a[1], false, Clash::Keep, &|_| Ok(()), &Job { progress: &|_, _, _| {}, cancel: &Default::default() }).unwrap();
    println!("{:.2}", t.elapsed().as_secs_f64());
    assert!(r.failed.is_empty(), "{:?}", &r.failed[..r.failed.len().min(3)]);
}
