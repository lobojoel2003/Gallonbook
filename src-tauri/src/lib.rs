//! Gallonbook desktop shell. The whole app talks to the core through one IPC
//! command, `api_call`, which is the same JSON API `gallonbook serve` exposes
//! over HTTP.

use gallonbook_core::{Book, api};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{Manager, State};

struct AppBook(Mutex<Book>);

/// Run an API method. `async` keeps database and sync work off the UI thread.
#[tauri::command(async)]
fn api_call(state: State<'_, AppBook>, method: String, params: Value) -> Result<Value, Value> {
    let mut book = state.0.lock().unwrap_or_else(|p| p.into_inner());
    api::call(&mut book, &method, params).map_err(|e| api::error_json(&e))
}

fn book_path(app: &tauri::App) -> Result<PathBuf, Box<dyn std::error::Error>> {
    if let Some(p) = std::env::var_os("GALLONBOOK_BOOK") {
        return Ok(PathBuf::from(p));
    }
    Ok(app.path().app_data_dir()?.join("book.gallonbook"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let path = book_path(app)?;
            let book = Book::open(&path)?;
            app.manage(AppBook(Mutex::new(book)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![api_call])
        .run(tauri::generate_context!())
        .expect("error while running Gallonbook");
}
