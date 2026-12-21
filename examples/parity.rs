//! The desktop side of web/parity.sh: prints the line for each file given, read by its file name
//! alone, the way a browser hands it over.

fn main() {
    for file in std::env::args_os().skip(1) {
        let path = std::path::PathBuf::from(&file);
        let Some(name) = path.file_name() else { continue };
        match std::fs::read(&path) {
            Ok(raw) => println!("{}", universal_save_editor::parity_report(std::path::Path::new(name), &raw)),
            Err(e) => println!("error {e}"),
        }
    }
}
