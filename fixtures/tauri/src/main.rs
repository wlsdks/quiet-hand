//! The sample page in a real Tauri window that never comes to the front.

#[tauri::command]
fn report(state: String) {
    // Written beside and moved, so that a test never reads half a file.
    let path = std::env::var("STATE").unwrap();
    std::fs::write(format!("{path}.new"), state).unwrap();
    std::fs::rename(format!("{path}.new"), path).unwrap();
}

fn main() {
    let mut app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![report])
        .setup(|app| {
            let width = app.primary_monitor()?.map_or(1440.0, |m| m.size().width as f64 / m.scale_factor());
            tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::default())
                .title("Sample")
                .inner_size(700.0, 600.0)
                .position(width - 3.0, 100.0)
                .focused(false)
                .build()?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .unwrap();
    // Set before the start: later the app has already come to the front.
    app.set_activation_policy(tauri::ActivationPolicy::Prohibited);
    app.run(|_, _| {});
}
