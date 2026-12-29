use monokeys_core::{
    adapters::{backup::FileBackupStore, hid::HidTransport, vial::VialKeyboard},
    usecase::session::Session,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let started = std::time::Instant::now();
    let keyboard = VialKeyboard::new(HidTransport::connect()?);
    let backups = FileBackupStore::new(FileBackupStore::default_directory());
    let session = Session::open(Box::new(keyboard), Box::new(backups))?;
    let info = session.info();
    println!(
        "{} {:016x} vial {} via {} in {:?}",
        info.definition.name,
        info.uid,
        info.vial_protocol,
        info.via_protocol,
        started.elapsed()
    );
    let current = session.current();
    for (layer, keys) in current.layers.iter().enumerate() {
        println!("layer {layer}");
        for row in keys.chunks(current.cols as usize) {
            let labels: Vec<_> = row.iter().map(|code| code.description()).collect();
            println!("  {}", labels.join(" | "));
        }
        println!("  encoders {:?}", current.encoders[layer]);
    }
    println!(
        "macros {:?}",
        current.macros.iter().filter(|m| !m.is_empty()).count()
    );
    println!("lighting {:?}", current.lighting);
    println!("settings {:?}", current.settings);
    Ok(())
}
