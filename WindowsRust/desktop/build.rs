fn main() {
    println!("cargo:rerun-if-changed=app.ico");
    winresource::WindowsResource::new()
        .set_icon("app.ico")
        .set("ProductName", "lickmydisk")
        .set("OriginalFilename", "lickmydisk.exe")
        .set("FileDescription", "lickmydisk")
        .compile()
        .expect("Windows SDK resource compiler");
}
