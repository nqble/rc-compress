//! "Remove metadata" of the right-click menu for videos and audio: a copy without the location, camera, date and title
//! details, its picture and sound copied bit for bit. Not one of the compression settings: compressO's "None" preset
//! (`shouldDisableCompression`) still encodes the video again, at a high quality, and audio at its usual one. Images
//! (`src/utils/removeMetadata.ts`) and PDFs (`pdf.rs`) have their own way.

use std::path::Path;
use std::process::Stdio;

use crate::core::domain::FileMetadata;
use crate::core::media_process::MediaProcessExecutorBuilder;

/// ffmpeg's arguments to copy `input` to `output` without its metadata. The cover of a music file and data tracks (e.g.
/// the positions a phone or drone records during a video) are details of the same kind, so they are left out.
fn copy_args(input: &Path, output: &Path) -> Vec<String> {
    let input = input.to_string_lossy();
    let output = output.to_string_lossy();
    [
        "-hide_banner", "-loglevel", "error", "-i", &input,
        // Video but not covers, all audio, all subtitles
        "-map", "0:V?", "-map", "0:a?", "-map", "0:s?",
        "-c", "copy", "-map_metadata", "-1", "-movflags", "+faststart", "-y", &output,
    ]
    .map(str::to_string)
    .to_vec()
}

/// Copies the video or audio file at `path` without its metadata, into the app's cache, and returns the copy. Cancelled
/// like a compression, by the queue item's `id`.
#[tauri::command]
pub async fn copy_without_metadata(
    app: tauri::AppHandle,
    // It belongs to the window running the queue, not to the main window, which may be closed meanwhile
    window: tauri::WebviewWindow,
    id: String,
    path: String,
) -> Result<FileMetadata, String> {
    let input = Path::new(&path);
    let extension = input
        .extension()
        .ok_or("The file has no extension")?
        .to_string_lossy()
        .to_lowercase();
    let output = crate::sys::fs::ensure_assets_dir(&app)?.join(format!("{}.{extension}", nanoid::nanoid!()));
    let mut command = crate::core::tool_bundle::command(&app, "ffmpeg")?;
    command
        .args(copy_args(input, &output))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    log::info!("[remove-metadata] Copying {path} without its metadata");
    let result = MediaProcessExecutorBuilder::new(app.clone())
        .owner_window(window.label())
        .command(command)
        .with_cancel_support(vec![id], None)
        .build()?
        .spawn_and_wait()
        .await;
    let copied = match result {
        Ok(status) if status.success() => crate::sys::fs::get_file_metadata(&output.to_string_lossy()),
        Ok(_) => Err("The file could not be copied without its metadata".to_string()),
        Err(error) => Err(error),
    };
    if copied.is_err() {
        let _ = std::fs::remove_file(&output);
    }
    copied
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picture_and_sound_are_copied_and_never_encoded_again() {
        let args = copy_args(Path::new("in.mp4"), Path::new("out.mp4"));
        let codec = args.iter().position(|arg| arg == "-c").expect("a codec is given");
        assert_eq!(args[codec + 1], "copy");
        assert!(!args.iter().any(|arg| arg.starts_with("-c:") || arg == "-crf" || arg.starts_with("-b:")));
        assert_eq!(args.last().unwrap(), "out.mp4");
    }

    #[test]
    fn metadata_covers_and_data_tracks_are_left_out() {
        let args = copy_args(Path::new("in.mp4"), Path::new("out.mp4"));
        let metadata = args.iter().position(|arg| arg == "-map_metadata").unwrap();
        assert_eq!(args[metadata + 1], "-1");
        let maps: Vec<_> = args.windows(2).filter(|pair| pair[0] == "-map").map(|pair| pair[1].as_str()).collect();
        assert_eq!(maps, ["0:V?", "0:a?", "0:s?"]);
    }
}
