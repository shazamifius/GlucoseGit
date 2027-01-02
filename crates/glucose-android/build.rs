//! **Ce qu'un vieil Android n'a pas fait tomber la construction** (🐞 677). Sans cet ordre, l'éditeur de liens laisse passer une
//! fonction que les bibliothèques de l'Android le plus ancien qu'on sert n'ont pas, et Glucose ne s'ouvre pas chez lui : le
//! système refuse la bibliothèque entière.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo:rustc-cdylib-link-arg=-Wl,-z,defs");
    }
}
