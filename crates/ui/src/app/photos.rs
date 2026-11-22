//! Contact photos: fetched from the phone when a row shows them, decoded off
//! the UI thread at the avatar's size, and uploaded once.

use std::path::{Path, PathBuf};

use crownos_myphone_core::bridge::link::{BlobUse, LinkCommand};
use crownui::prelude::{Cx, Runtime, Size};

use crate::state::{Photo, Store};

/// Device pixels across the largest avatar a photo fills.
const PHOTO_EDGE_PX: u32 = 192;

struct Decoded {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

/// Fetches `key` unless it is fetched, held or known missing, and the phone
/// shares photos at all.
pub fn request(runtime: &mut Runtime, store: Store, key: &str) {
    let shares_photos = store.current.with(runtime, |state| {
        state.contacts.is_some_and(|contacts| contacts.photos)
    });
    let Some(device) = store.selected.get(runtime).filter(|_| shares_photos) else {
        return;
    };
    let known = store
        .photos
        .images
        .with(runtime, |images| images.contains_key(key));
    if known {
        return;
    }
    store.photos.images.update(runtime, |images| {
        images.insert(key.to_owned(), Photo::Fetching);
    });
    store.send(
        runtime,
        LinkCommand::FetchBlob {
            device,
            blob: BlobUse::ContactPhoto,
            key: key.to_owned(),
        },
    );
}

pub fn received(cx: &mut Cx, store: Store, key: String, file: Result<PathBuf, String>) {
    let Ok(path) = file else {
        settle(cx, store, key, Photo::Missing);
        return;
    };
    let decode = async move { tokio::task::spawn_blocking(move || decode(&path)).await };
    cx.spawn(decode, move |cx, decoded| {
        let photo = match decoded {
            Ok(Some(decoded)) => {
                let image = cx.register_image(decoded.width, decoded.height, decoded.rgba);
                Photo::Ready {
                    image,
                    size: Size::new(decoded.width as f32, decoded.height as f32),
                }
            }
            _ => Photo::Missing,
        };
        let fetching = store
            .photos
            .images
            .try_update(cx, |images| matches!(images.get(&key), Some(Photo::Fetching)));
        match (fetching, photo) {
            (Some(true), photo) => settle(cx, store, key, photo),
            (_, Photo::Ready { image, .. }) => cx.release_image(image),
            _ => {}
        }
    });
}

fn settle(cx: &mut Cx, store: Store, key: String, photo: Photo) {
    store.photos.images.update(cx, |images| {
        images.insert(key, photo);
    });
    store.photos.revision.update(cx, |revision| *revision += 1);
}

/// Releases every photo, for another phone.
pub fn forget(cx: &mut Cx, store: Store) {
    let images = store
        .photos
        .images
        .update(cx, std::mem::take)
        .into_values()
        .filter_map(|photo| match photo {
            Photo::Ready { image, .. } => Some(image),
            Photo::Fetching | Photo::Missing => None,
        })
        .collect::<Vec<_>>();
    for image in images {
        cx.release_image(image);
    }
    store.photos.revision.update(cx, |revision| *revision += 1);
}

fn decode(path: &Path) -> Option<Decoded> {
    let picture = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?
        .thumbnail(PHOTO_EDGE_PX, PHOTO_EDGE_PX)
        .into_rgba8();
    let (width, height) = picture.dimensions();
    Some(Decoded {
        width,
        height,
        rgba: picture.into_raw(),
    })
}
