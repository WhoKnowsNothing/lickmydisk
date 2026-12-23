fn main() {
    println!("cargo:rerun-if-changed=../desktop/app.ico");
    winresource::WindowsResource::new()
        .set_icon("../desktop/app.ico")
        .set("ProductName", "lickmydisk")
        .set("OriginalFilename", "lmd.exe")
        .set("FileDescription", "lickmydisk CLI")
        .compile()
        .expect("Windows SDK resource compiler");
}
