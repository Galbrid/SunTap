use std::path::PathBuf;

fn main() {
    let hash="../../target/narrator.sha256";
    println!("cargo:rerun-if-changed={hash}");
    if let Ok(digest)=std::fs::read_to_string(hash){
        println!("cargo:rustc-env=NARRATOR_SHA256={}",digest.trim());
        println!("cargo:rustc-env=NARRATOR_SIZE={}",std::fs::metadata("../../target/narrator.zip").unwrap().len());
    }
    let source = "../../assets/suntap.png";
    println!("cargo:rerun-if-changed={source}");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let logo = image::open(source).unwrap().thumbnail(256, 256).into_rgba8();
    std::fs::write(out.join("logo.rgba"), logo.as_raw()).unwrap();
    logo.save(out.join("suntap.png")).unwrap();
    let ico = out.join("suntapbeta.ico");
    logo.save(&ico).unwrap();
    winresource::WindowsResource::new()
        .set_icon(ico.to_str().unwrap())
        .set("ProductName", "SunTap Beta")
        .set("FileDescription", "SunTap Beta")
        .compile().unwrap();
}
