//! Вшивает значок в файл программы для Windows, чтобы он был виден в проводнике и на панели задач.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
            return;
        }
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/icon.ico");
        resource.set("ProductName", "Exile Lens");
        resource.set("FileDescription", "Exile Lens");
        // Без компилятора ресурсов программа всё равно собирается, только без значка у файла.
        if let Err(error) = resource.compile() {
            println!("cargo:warning=the icon was not embedded into the program file: {error}");
        }
    }
}
