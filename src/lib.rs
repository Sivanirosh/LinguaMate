pub mod book;
pub mod examples;

#[cfg(target_arch = "wasm32")]
mod reader;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    if let Err(error) = reader::start() {
        web_sys::console::error_1(&error);
        if let Some(status) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|document| document.get_element_by_id("loading"))
        {
            status.set_class_name("error");
            status.set_text_content(Some(&format!(
                "The book could not be opened. {}",
                error.as_string().unwrap_or_default()
            )));
        }
    }
}
