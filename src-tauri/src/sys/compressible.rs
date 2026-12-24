//! Which files rc-compress can make smaller, by their extension: the ones the right-click menu queues. Anything else
//! (a `.txt`, a `.zip`) is skipped without a trace instead of failing in the queue.
//!
//! The list must match the app's `inputExtensions` (`src/types/compression.ts`) plus PDFs;
//! `scripts/test-compressible.mjs` checks that. It is kept here, not only sent by the windows, because a launch from
//! the menu queues its files before any window has loaded.

use std::path::Path;

/// Videos, images, audio (`inputExtensions` in `compression.ts`; `gif` is listed once) and PDFs, lower case
pub const COMPRESSIBLE_EXTENSIONS: [&str; 36] = [
    // Video
    "mp4", "mov", "mkv", "webm", "avi", "ts", "gif", "m4v", "mts", "m2ts",
    // Image
    "png", "jpg", "jpeg", "webp", "svg", "avif", "jxl", "heic", "heif", "bmp", "tiff", "tif",
    // Audio
    "mp3", "m4a", "wav", "flac", "ogg", "opus", "aac", "m4b", "aiff", "aif", "wma", "oga", "mp2",
    // PDF
    "pdf",
];

/// Whether rc-compress can compress this file, by its extension (any case)
pub fn is_compressible(path: &str) -> bool {
    let Some(extension) = Path::new(path).extension().and_then(|extension| extension.to_str()) else {
        return false;
    };
    let extension = extension.to_lowercase();
    COMPRESSIBLE_EXTENSIONS.contains(&extension.as_str())
}

/// Whether a file named like a video is TypeScript source code, which shares `.ts` and `.mts` with
/// MPEG-TS: a folder with code in it would fill the queue with failures. A file that can't be read is
/// left to the queue, which says why.
pub fn is_source_code(path: &str) -> bool {
    let is_shared_name = Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| ["ts", "mts"].contains(&extension.to_lowercase().as_str()));
    is_shared_name && super::fs::is_mpeg_ts_file(path).is_ok_and(|is_video| !is_video)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typescript_is_told_from_mpeg_ts_by_its_content() {
        let dir = std::env::temp_dir().join(format!("compresso-ts-{}", nanoid::nanoid!()));
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, content: &[u8]| {
            let path = dir.join(name);
            std::fs::write(&path, content).unwrap();
            path.to_string_lossy().to_string()
        };
        let mut video = vec![0u8; 188 * 4];
        for packet in video.chunks_mut(188) {
            packet[0] = 0x47;
        }
        // M2TS, as cameras write in `.mts`: a 4-byte timestamp before each packet
        let mut camera_video = vec![0u8; 192 * 4];
        for packet in camera_video.chunks_mut(192) {
            packet[4] = 0x47;
        }
        assert!(is_source_code(&write("index.ts", b"export const a = 1\n")));
        assert!(is_source_code(&write("build.MTS", b"")));
        assert!(!is_source_code(&write("recording.ts", &video)));
        assert!(!is_source_code(&write("camera.mts", &camera_video)));
        assert!(!is_source_code(&write("clip.mp4", b"not a video")));
        assert!(!is_source_code(&dir.join("gone.ts").to_string_lossy()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn media_and_pdfs_are_compressible() {
        for path in ["a.MP4", "b.jpg", "c.heic", "d.wav", "e.mp2", "C:\\docs\\f.PDF"] {
            assert!(is_compressible(path), "{path}");
        }
    }

    #[test]
    fn other_files_are_not() {
        for path in ["notes.txt", "photos.zip", "setup.exe", "no-extension", "archive.pdf.zip"] {
            assert!(!is_compressible(path), "{path}");
        }
    }
}
