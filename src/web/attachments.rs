use axum::body::{Body, Bytes};
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, MethodRouter};
use std::collections::HashMap;
use std::path::Path as StdPath;
use std::sync::{Arc, Mutex};
use tokio::fs::File;
use tokio::process::Command;
use tokio::sync::{broadcast, Semaphore};
use tokio_util::io::ReaderStream;

use crate::db::queries;
use crate::state::AppState;

pub async fn download(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<impl IntoResponse, StatusCode> {
    let attachment = {
        let conn = state.db.lock().unwrap();
        queries::get_attachment(&conn, id).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    };

    let attachment = attachment.ok_or(StatusCode::NOT_FOUND)?;

    let path = attachment.existing_path().ok_or(StatusCode::NOT_FOUND)?;
    let file = File::open(path).await.map_err(|err| match err.kind() {
        std::io::ErrorKind::NotFound => StatusCode::NOT_FOUND,
        std::io::ErrorKind::PermissionDenied => StatusCode::FORBIDDEN,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    })?;
    let stream = ReaderStream::new(file);
    let body = Body::from_stream(stream);

    let content_type = attachment.inferred_content_type();

    let display = attachment.display_name().to_string();
    let disposition = format!("attachment; filename=\"{display}\"");

    Ok((
        [
            (header::CONTENT_TYPE, content_type.to_string()),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        body,
    ))
}

pub async fn preview(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<impl IntoResponse, StatusCode> {
    let attachment = {
        let conn = state.db.lock().unwrap();
        queries::get_attachment(&conn, id).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    };

    let attachment = attachment.ok_or(StatusCode::NOT_FOUND)?;
    let path = attachment.existing_path().ok_or(StatusCode::NOT_FOUND)?;
    let content_type = attachment.inferred_content_type();

    if attachment.mime_category() == "image" {
        if should_transcode_image_preview(&attachment) {
            let data = generate_image_preview(&path, 1800)
                .await
                .ok_or(StatusCode::NOT_FOUND)?;
            return Ok((
                [
                    (header::CONTENT_TYPE, "image/jpeg".to_string()),
                    (header::CONTENT_DISPOSITION, "inline".to_string()),
                    (header::CACHE_CONTROL, "public, max-age=3600".to_string()),
                ],
                Body::from(data),
            ));
        }
    }

    let file = File::open(path).await.map_err(|_| StatusCode::NOT_FOUND)?;
    let stream = ReaderStream::new(file);
    let body = Body::from_stream(stream);

    Ok((
        [
            (header::CONTENT_TYPE, content_type.to_string()),
            (header::CONTENT_DISPOSITION, "inline".to_string()),
            (header::CACHE_CONTROL, "public, max-age=3600".to_string()),
        ],
        body,
    ))
}

const THUMBNAIL_SIZE: u32 = 300;
const MAX_THUMBNAIL_JOBS: usize = 4;
type ThumbnailResult = Result<Bytes, StatusCode>;

struct ThumbnailJobs {
    slots: Semaphore,
    active: Mutex<HashMap<i64, broadcast::Sender<ThumbnailResult>>>,
}

pub fn thumbnail_route() -> MethodRouter<AppState> {
    let jobs = Arc::new(ThumbnailJobs {
        slots: Semaphore::new(MAX_THUMBNAIL_JOBS),
        active: Mutex::new(HashMap::new()),
    });
    get(move |State(state), Path(id)| thumbnail(state, id, jobs))
}

impl ThumbnailJobs {
    fn subscribe(
        self: &Arc<Self>,
        state: AppState,
        id: i64,
    ) -> broadcast::Receiver<ThumbnailResult> {
        let mut active = self.active.lock().unwrap();
        if let Some(sender) = active.get(&id) {
            return sender.subscribe();
        }

        let (sender, receiver) = broadcast::channel(1);
        active.insert(id, sender);

        // A disconnected first request must not cancel work shared with other viewers.
        let jobs = Arc::clone(self);
        tokio::spawn(async move {
            let _slot = jobs.slots.acquire().await.unwrap();
            {
                let mut active = jobs.active.lock().unwrap();
                if active[&id].receiver_count() == 0 {
                    active.remove(&id);
                    return;
                }
            }

            let result = generate_thumbnail(state, id).await;
            let sender = jobs.active.lock().unwrap().remove(&id).unwrap();
            let _ = sender.send(result);
        });
        receiver
    }
}

async fn thumbnail(
    state: AppState,
    id: i64,
    jobs: Arc<ThumbnailJobs>,
) -> Result<impl IntoResponse, StatusCode> {
    let data = jobs
        .subscribe(state, id)
        .recv()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)??;
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            (header::CACHE_CONTROL, "private, no-store"),
        ],
        data,
    ))
}

async fn generate_thumbnail(state: AppState, id: i64) -> ThumbnailResult {
    let attachment = {
        let conn = state.db.lock().unwrap();
        queries::get_attachment(&conn, id).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    };
    let attachment = attachment.ok_or(StatusCode::NOT_FOUND)?;
    let is_video = match attachment.mime_category() {
        "image" => false,
        "video" => true,
        _ => return Err(StatusCode::NOT_FOUND),
    };
    let path = attachment.existing_path().ok_or(StatusCode::NOT_FOUND)?;

    #[cfg(target_os = "macos")]
    if is_video
        || matches!(
            attachment.inferred_content_type(),
            "image/jpeg" | "image/heic" | "image/heif" | "image/heic-sequence"
        )
    {
        let path = path.to_owned();
        if let Ok(Some(jpeg)) =
            tokio::task::spawn_blocking(move || native_thumbnail(&path, is_video)).await
        {
            return Ok(jpeg);
        }
    }

    let data = if is_video {
        generate_video_thumbnail(&path).await
    } else {
        generate_image_preview(&path, THUMBNAIL_SIZE).await
    };
    data.map(Bytes::from).ok_or(StatusCode::NOT_FOUND)
}

#[cfg(target_os = "macos")]
fn native_thumbnail(path: &StdPath, is_video: bool) -> Option<Bytes> {
    use core_foundation::{
        base::TCFType,
        data::{CFData, CFDataRef},
        url::{CFURLRef, CFURL},
    };

    unsafe extern "C" {
        fn imessage_create_thumbnail(url: CFURLRef, is_video: bool, size: u32) -> CFDataRef;
    }

    let url = CFURL::from_path(path, false)?;
    // The bridge borrows the URL for this call and returns a retained JPEG or null.
    let data =
        unsafe { imessage_create_thumbnail(url.as_concrete_TypeRef(), is_video, THUMBNAIL_SIZE) };
    if data.is_null() {
        return None;
    }
    let jpeg = unsafe { CFData::wrap_under_create_rule(data) };
    Some(Bytes::copy_from_slice(jpeg.bytes()))
}

async fn generate_image_preview(path: &StdPath, max_dimension: u32) -> Option<Vec<u8>> {
    let jpeg = tokio::task::spawn_blocking({
        let path = path.to_path_buf();
        move || {
            let img = image::ImageReader::open(path)
                .ok()?
                .with_guessed_format()
                .ok()?
                .decode()
                .ok()?;
            let thumbnail = img.thumbnail(max_dimension, max_dimension);
            let mut cursor = std::io::Cursor::new(Vec::new());
            thumbnail
                .write_to(&mut cursor, image::ImageFormat::Jpeg)
                .ok()?;
            Some(cursor.into_inner())
        }
    })
    .await
    .ok()
    .flatten();

    match jpeg {
        Some(data) => Some(data),
        None => generate_image_preview_with_sips(path, max_dimension).await,
    }
}

async fn generate_image_preview_with_sips(path: &StdPath, max_dimension: u32) -> Option<Vec<u8>> {
    let temp_file = tempfile::NamedTempFile::with_suffix(".jpg").ok()?;
    let temp_path = temp_file.path().to_path_buf();
    let max_dimension = max_dimension.to_string();

    let output = Command::new("sips")
        .args([
            "-s",
            "format",
            "jpeg",
            "-Z",
            max_dimension.as_str(),
            path.to_str()?,
            "--out",
            temp_path.to_str()?,
        ])
        .output()
        .await
        .ok()?;

    if !output.status.success() {
        return None;
    }

    tokio::fs::read(&temp_path).await.ok()
}

fn should_transcode_image_preview(attachment: &queries::AttachmentRow) -> bool {
    attachment
        .mime_type
        .as_deref()
        .map(|mime| {
            mime.eq_ignore_ascii_case("image/heic") || mime.eq_ignore_ascii_case("image/heif")
        })
        .unwrap_or(false)
        || attachment
            .display_name()
            .rsplit('.')
            .next()
            .map(|ext| matches!(ext.to_ascii_lowercase().as_str(), "heic" | "heif"))
            .unwrap_or(false)
}

async fn generate_video_thumbnail(path: &StdPath) -> Option<Vec<u8>> {
    let scale =
        format!("scale={THUMBNAIL_SIZE}:{THUMBNAIL_SIZE}:force_original_aspect_ratio=decrease");
    let output = Command::new("ffmpeg")
        .args(["-nostdin", "-loglevel", "error", "-ss", "0.5", "-i"])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            &scale,
            "-q:v",
            "2",
            "-c:v",
            "mjpeg",
            "-f",
            "image2pipe",
            "pipe:1",
        ])
        .output()
        .await
        .ok()?;
    (output.status.success() && !output.stdout.is_empty()).then_some(output.stdout)
}
