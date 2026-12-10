#[tauri::command]
pub async fn select_folder(
    dialog_title: String,
) -> Result<Option<String>, crate::models::AppError> {
    let selected = rfd::AsyncFileDialog::new()
        .set_title(dialog_title)
        .pick_folder()
        .await;
    Ok(selected.map(|folder| folder.path().to_string_lossy().into_owned()))
}
