//! The artwork of the asset repository of Halloween (`UnknownsHalloween-Assets`, packages), through the store of the base mod.
use common::store::Store;
use game::*;

pub fn store() -> &'static Store { &hw_base::STORE }

/// The whole file inside one of the packages.
pub fn read(name: &str) -> Option<Vec<u8>> { store().read(name) }
/// All packages whose name begins like this are there.
pub fn ready(prefix: &str) -> bool { store().all_ready(prefix) }
pub fn exists(name: &str) -> bool { store().exists(name) }

/// A png of the packages as texture, readable no more. NULL when it is not here. The caller keeps or destroys it.
pub fn texture(file: &str) -> Texture2D {
    let Some(data) = read(file) else { return Texture2D::NULL };
    let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(2, 2, TextureFormat::RGBA32, false);
    if !ImageConversion::LoadImage_Texture2D_Array_Boolean(t, bytes(&data), true) { UObject::Destroy(t); return Texture2D::NULL; }
    t.set_wrapMode(TextureWrapMode::Clamp);
    game::keep(t);
    t
}
