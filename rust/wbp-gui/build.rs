//! On Windows, the program's own icon (the one Explorer, the taskbar pin and shortcuts show) is the pup from the
//! installer, `installer/pup.ico`. The window's icon is set separately, from "app.icon".

fn main() {
    println!("cargo:rerun-if-changed=../../installer/pup.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../installer/pup.ico");
        if let Err(e) = res.compile() {
            println!("cargo:warning=the exe has no icon: {e}");
        }
    }
}
