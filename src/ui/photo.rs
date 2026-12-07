//! Foto de perfil: elegir un archivo de imagen y dejarlo en el cuadrado RGB que viaja por la sala.
use std::path::Path;
use voicenest::FACE_SIDE;

/// Abre el selector de archivos de Windows y prepara la imagen elegida.
/// `None` si se cancela; `Some(Err)` si el archivo no se pudo leer como imagen.
pub fn pick() -> Option<Result<Vec<u8>, String>> {
    let file = rfd::FileDialog::new().set_title("Elige tu foto de perfil")
        .add_filter("Imágenes", &["png", "jpg", "jpeg", "bmp", "gif", "webp"]).pick_file()?;
    Some(load(&file).ok_or_else(|| "No se pudo leer esa imagen. Prueba con un PNG o un JPG.".to_owned()))
}

/// Recorta al centro, respeta el giro que guardan las cámaras y reduce al tamaño de una foto.
fn load(file: &Path) -> Option<Vec<u8>> {
    use image::ImageDecoder;
    let mut decoder = image::ImageReader::open(file).ok()?.with_guessed_format().ok()?.into_decoder().ok()?;
    let orientation = decoder.orientation().ok()?;
    let mut picture = image::DynamicImage::from_decoder(decoder).ok()?;
    picture.apply_orientation(orientation);
    let side = FACE_SIDE as u32;
    Some(picture.resize_to_fill(side, side, image::imageops::FilterType::Lanczos3).to_rgb8().into_raw())
}
