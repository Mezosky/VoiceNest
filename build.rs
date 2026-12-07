fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/voicenest.ico");
        winresource::WindowsResource::new()
            .set_icon("assets/voicenest.ico")
            .set("ProductName", "VoiceNest")
            .set("FileDescription", "VoiceNest")
            .compile().expect("No se pudo compilar el recurso de Windows");
    }
}
