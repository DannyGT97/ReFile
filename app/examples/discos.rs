//! Lee la lista de discos como ReFile y dice qué contesta Windows. Solo lectura: no incluye nada que formatee.
#[allow(dead_code)]
#[path = "../src/wmi.rs"]
mod wmi;

fn main() {
    for text in ["SELECT * FROM MSFT_Disk", "SELECT * FROM MSFT_Partition", "SELECT * FROM MSFT_Volume"] {
        let all = wmi::aside(move |w| {
            Ok(w.query(text)?.iter().map(|o| (o.text("FriendlyName").or(o.text("FileSystem")), o.number("DriveLetter"), o.number("Size"), o.number("BusType"), o.yes("IsBoot"))).collect::<Vec<_>>())
        });
        println!("{text}: {all:?}");
    }
}
