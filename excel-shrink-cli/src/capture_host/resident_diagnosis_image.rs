//! Binary images for targeted diagnosis commands, owned by an authenticated resident.
use super::*;
use std::io::Cursor;

/// Publish one image for the active capture command; identical retries are safe.
/// The browser cannot choose a local destination or upload for a peer command.
pub(super) async fn upload(
    State(host): State<Arc<Host>>,
    RoutePath((id, command)): RoutePath<(String, String)>,
    Query(parameters): Parameters,
    request: Request,
) -> JsonResponse {
    safe_id(&id)?;
    safe_id(&command)?;
    let mut client = host.authenticated(&id, request.headers()).await?;
    if client.active_command.as_deref() != Some(&command)
        || client.active_payload["kind"] != "diagnosis"
        || client.active_payload["operation"] != "targeted"
        || !matches!(
            client.active_payload["request"]["kind"].as_str(),
            Some("capture" | "capture_chart" | "capture_many")
        )
        || !client.error.is_null()
    {
        return Err(ApiError::conflict(
            "Image does not belong to an active targeted capture.",
        ));
    }
    let name = if client.active_payload["request"]["kind"] == "capture_many" {
        let index = parameters
            .get("index")
            .and_then(|text| text.parse::<usize>().ok())
            .ok_or_else(|| ApiError::bad_request("Missing capture image index"))?;
        let count = client.active_payload["request"]["ranges"]
            .as_array()
            .map(Vec::len)
            .unwrap_or(0);
        if count == 0 || count > crate::capture_settings::MAX_CAPTURE_RANGES || index >= count {
            return Err(ApiError::bad_request(
                "Capture image index is outside its command",
            ));
        }
        format!("{command}-{index}.image")
    } else {
        if parameters.contains_key("index") {
            return Err(ApiError::bad_request(
                "Single capture cannot select an image index",
            ));
        }
        format!("{command}.image")
    };
    let bytes = axum::body::to_bytes(request.into_body(), MAX_IMAGE_BYTES)
        .await
        .map_err(ApiError::bad_request)?;
    let reader = image::ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(ApiError::bad_request)?;
    if !matches!(
        reader.format(),
        Some(image::ImageFormat::Png | image::ImageFormat::Jpeg)
    ) {
        return Err(ApiError::bad_request("Expected a PNG or JPEG capture."));
    }
    // Header dimensions alone also accept a truncated IDAT stream. Reject an
    // invalid PNG before immutable publication, so this one image can be retried.
    if reader.format() == Some(image::ImageFormat::Png) {
        super::super::classic::check_png(&bytes).map_err(|error| {
            ApiError::bad_request(format!("INVALID_CAPTURE_PNG: {error}"))
        })?;
    }
    let (width, height) = reader.into_dimensions().map_err(ApiError::bad_request)?;
    if width == 0 || height == 0 {
        return Err(ApiError::bad_request("Empty capture."));
    }
    let sha256 = format!("{:x}", Sha256::digest(&bytes));
    let path = host.session.join("diagnosis-images").join(&id).join(name);
    // Limit links per blob on filesystems with a hard-link count ceiling.
    // Command retries do not advance this bucket or create a second command path.
    let pool = path.parent().unwrap().join("blobs")
        .join((client.command_count / 512).to_string())
        .join(format!("{sha256}.image"));
    publish_targeted_image(&path, &pool, &bytes).await?;
    client.last_activity_at = now_iso();
    Ok(Json(
        json!({"image_path":path,"sha256":sha256,"image_bytes":bytes.len(),"width":width,"height":height}),
    ))
}

/// Preserve exact encoded evidence while sharing immutable, byte-identical captures.
/// Unsupported hard links retain ordinary copies; publication never overwrites a retry.
async fn publish_targeted_image(path: &Path, pool: &Path, bytes: &[u8]) -> HttpResult<()> {
    if path.try_exists()? {
        if tokio::fs::read(path).await? != bytes {
            return Err(ApiError::conflict("Image retry differs from the published capture."));
        }
        return Ok(());
    }
    if pool.try_exists()? {
        if tokio::fs::read(pool).await? != bytes {
            return Err(ApiError::conflict("Pooled capture differs from its content identity."));
        }
    } else {
        write_bytes(pool, bytes, false).await?;
    }
    if tokio::fs::hard_link(pool, path).await.is_err() {
        write_bytes(path, bytes, false).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn authenticates_binds_validates_and_retries_binary_images() -> anyhow::Result<()> {
        let directory =
            std::env::temp_dir().join(format!("diagnosis-image-{}", uuid::Uuid::new_v4()));
        let mut client = Client::new();
        client.token = "worker-token".into();
        client.active_command = Some("capture-1".into());
        client.active_payload =
            json!({"kind":"diagnosis","operation":"targeted","request":{"kind":"capture"}});
        let host = Arc::new(Host {
            session: directory.clone(),
            launcher_token: None,
            control_root: None,
            primary_clients: vec!["one".into()],
            clients: RwLock::new(HashMap::from([(
                "one".into(),
                Arc::new(Mutex::new(client)),
            )])),
            dispatch: Mutex::new(Dispatch {
                resetting: HashSet::new(),
                paused: false,
            }),
            events: events::Changes::new(),
            coordinator_token: None,
            diagnostics: None,
        });
        let mut bytes = Cursor::new(Vec::new());
        image::RgbImage::new(2, 3).write_to(&mut bytes, image::ImageFormat::Png)?;
        let bytes = bytes.into_inner();
        let request = |token: &str, bytes: Vec<u8>| {
            Request::builder()
                .header("X-Client-Token", token)
                .body(axum::body::Body::from(bytes))
                .unwrap()
        };
        let args = || RoutePath(("one".into(), "capture-1".into()));
        assert!(upload(
            State(host.clone()),
            args(),
            Query(HashMap::new()),
            request("wrong", bytes.clone())
        )
        .await
        .is_err());
        assert!(upload(
            State(host.clone()),
            RoutePath(("one".into(), "other".into())),
            Query(HashMap::new()),
            request("worker-token", bytes.clone())
        )
        .await
        .is_err());
        assert!(upload(
            State(host.clone()),
            args(),
            Query(HashMap::new()),
            request("worker-token", b"invalid".to_vec())
        )
        .await
        .is_err());
        let mut bad_crc = bytes.clone();
        let idat = bad_crc.windows(4).position(|part| part == b"IDAT").unwrap();
        bad_crc[idat + 4] ^= 1;
        for invalid in [bytes[..bytes.len() - 1].to_vec(), bad_crc] {
            assert!(upload(
                State(host.clone()),
                args(),
                Query(HashMap::new()),
                request("worker-token", invalid),
            )
            .await
            .is_err());
            assert!(!directory.join("diagnosis-images/one/capture-1.image").exists());
        }
        let first = upload(
            State(host.clone()),
            args(),
            Query(HashMap::new()),
            request("worker-token", bytes.clone()),
        )
        .await
        .unwrap()
        .0;
        let second = upload(
            State(host.clone()),
            args(),
            Query(HashMap::new()),
            request("worker-token", bytes.clone()),
        )
        .await
        .unwrap()
        .0;
        assert_eq!(first, second);
        let mut other = Cursor::new(Vec::new());
        image::RgbImage::new(3, 4).write_to(&mut other, image::ImageFormat::Png)?;
        assert!(upload(
            State(host.clone()),
            args(),
            Query(HashMap::new()),
            request("worker-token", other.into_inner()),
        )
        .await
        .is_err());
        assert_eq!(
            tokio::fs::read(first["image_path"].as_str().unwrap()).await?,
            bytes
        );
        let mut changed = bytes.clone();
        changed.extend_from_slice(b"different encoding");
        assert!(upload(
            State(host.clone()),
            args(),
            Query(HashMap::new()),
            request("worker-token", changed)
        )
        .await
        .is_err());
        let shared = host.find_client("one").await.unwrap();
        {
            let mut client = shared.lock().await;
            client.active_payload["request"]["kind"] = json!("capture_many");
            client.active_payload["request"]["ranges"] = json!([{"range":"A1"},{"range":"A2"}]);
        }
        assert!(upload(
            State(host.clone()),
            args(),
            Query(HashMap::new()),
            request("worker-token", bytes.clone())
        )
        .await
        .is_err());
        let slot = |index: &str| Query(HashMap::from([("index".into(), index.into())]));
        assert!(upload(
            State(host.clone()),
            args(),
            slot("2"),
            request("worker-token", bytes.clone())
        )
        .await
        .is_err());
        let left = upload(
            State(host.clone()),
            args(),
            slot("0"),
            request("worker-token", bytes.clone()),
        )
        .await
        .unwrap()
        .0;
        let right = upload(
            State(host),
            args(),
            slot("1"),
            request("worker-token", bytes.clone()),
        )
        .await
        .unwrap()
        .0;
        assert_ne!(left["image_path"], right["image_path"]);
        assert_eq!(
            tokio::fs::read(right["image_path"].as_str().unwrap()).await?,
            bytes
        );
        tokio::fs::remove_dir_all(directory).await?;
        Ok(())
    }
    #[tokio::test]
    async fn pooled_images_survive_moves_and_reject_conflicting_retries() -> anyhow::Result<()> {
        let root = std::env::temp_dir().join(format!("image-pool-{}", uuid::Uuid::new_v4()));
        let pool = root.join("blobs/0/content.image");
        let first = root.join("first.image");
        let second = root.join("second.image");
        let moved = root.join("evidence.png");
        publish_targeted_image(&first, &pool, b"immutable pixels").await.unwrap();
        tokio::fs::rename(&first, &moved).await?;
        publish_targeted_image(&second, &pool, b"immutable pixels").await.unwrap();
        assert_eq!(tokio::fs::read(&moved).await?, b"immutable pixels");
        assert_eq!(tokio::fs::read(&second).await?, b"immutable pixels");
        assert!(publish_targeted_image(&second, &pool, b"different").await.is_err());
        assert!(publish_targeted_image(&first, &pool, b"different").await.is_err());
        assert_eq!(tokio::fs::read(&pool).await?, b"immutable pixels");
        // A missing destination parent forces the ordinary-copy fallback.
        let fallback = root.join("new-directory/fallback.image");
        publish_targeted_image(&fallback, &pool, b"immutable pixels").await.unwrap();
        assert_eq!(tokio::fs::read(fallback).await?, b"immutable pixels");
        tokio::fs::remove_file(&pool).await?;
        assert_eq!(tokio::fs::read(&moved).await?, b"immutable pixels");
        assert_eq!(tokio::fs::read(&second).await?, b"immutable pixels");
        tokio::fs::remove_dir_all(root).await?;
        Ok(())
    }

}
