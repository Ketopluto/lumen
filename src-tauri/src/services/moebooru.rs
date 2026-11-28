use crate::models::*;
use crate::services::api_client::ApiClient;
use crate::services::booru::suggestive;
use crate::utils::url_encode;
use serde::Deserialize;

const PER_PAGE: u32 = 60;
/// Animated posts are rarer than stills, so they are allowed to be a little smaller.
const MIN_ANIMATED_WIDTH: u32 = 1000;
const MIN_WIDTH: u32 = 1280;

/// A board running Moebooru, which several anime wallpaper sites do with the same JSON shape:
/// `/post.json?tags=&limit=&page=`, posts rated s/q/e, one file plus a sample and a preview.
///
/// Adding another one of these is a line in [`BOARDS`], not another service.
pub struct Board {
    /// Also the `source` every wallpaper from here is stamped with, so history keeps working.
    pub id: &'static str,
    pub api: &'static str,
}

pub const KONACHAN: Board = Board {
    id: "konachan",
    // The safe-only mirror of konachan.com.
    api: "https://konachan.net/post.json",
};

pub const YANDERE: Board = Board {
    id: "yandere",
    api: "https://yande.re/post.json",
};

pub struct MoebooruService;

#[derive(Deserialize)]
struct Post {
    id: u64,
    width: Option<u32>,
    height: Option<u32>,
    rating: Option<String>,
    tags: Option<String>,
    file_url: Option<String>,
    jpeg_url: Option<String>,
    sample_url: Option<String>,
    preview_url: Option<String>,
    author: Option<String>,
}

/// Only the moving formats: a post can carry the `animated` tag and still be a JPEG.
fn animated_media_type(url: &str) -> Option<MediaType> {
    match url.rsplit('.').next().map(str::to_lowercase).as_deref() {
        Some("gif") => Some(MediaType::Gif),
        Some("webm") | Some("mp4") => Some(MediaType::Video),
        _ => None,
    }
}

fn absolute(url: String) -> String {
    if url.starts_with("//") {
        format!("https:{}", url)
    } else {
        url
    }
}

impl MoebooruService {
    pub async fn search(board: &Board, params: &SearchParams) -> Result<SearchResult, String> {
        Self::search_board(board, params, false).await
    }

    /// The same board filtered to its animated posts: a small collection, but every one of them
    /// is a wallpaper rather than a reaction GIF, which is rare for moving anime art.
    pub async fn search_animated(board: &Board, params: &SearchParams) -> Result<SearchResult, String> {
        Self::search_board(board, params, true).await
    }

    async fn search_board(board: &Board, params: &SearchParams, animated: bool) -> Result<SearchResult, String> {
        let page = params.page();
        // These boards search by tag: "solo leveling" -> "solo_leveling".
        let mut tags = vec!["rating:safe".to_string()];
        if animated {
            tags.push("animated".into());
        }
        match params.query() {
            Some(q) => tags.push(q.to_lowercase().split_whitespace().collect::<Vec<_>>().join("_")),
            None => tags.push("order:score".into()),
        }
        let url = format!(
            "{}?tags={}&limit={}&page={}",
            board.api,
            url_encode(&tags.join(" ")),
            PER_PAGE,
            page
        );
        let posts: Vec<Post> = ApiClient::get_json(&url, &[]).await?;
        let full_page = posts.len() as u32 >= PER_PAGE;

        let wallpapers = posts
            .into_iter()
            .filter(|p| p.rating.as_deref() == Some("s"))
            // yande.re's "safe" is a good deal less safe than Konachan's.
            .filter(|p| !suggestive(p.tags.as_deref().unwrap_or_default()))
            .filter(|p| {
                let floor = if animated { MIN_ANIMATED_WIDTH } else { MIN_WIDTH };
                matches!((p.width, p.height), (Some(w), Some(h)) if w >= floor && w >= h)
            })
            .filter_map(|p| {
                // The jpeg is a still frame, so an animated post has to use the original file or
                // the wallpaper would not move.
                let url = if animated {
                    absolute(p.file_url?)
                } else {
                    p.jpeg_url.or(p.file_url).map(absolute)?
                };
                let media_type = if animated {
                    animated_media_type(&url)?
                } else {
                    MediaType::Image
                };
                Some(WallpaperInfo {
                    id: format!("{}_{}", board.id, p.id),
                    source: board.id.into(),
                    source_id: Some(p.id.to_string()),
                    url,
                    // The grid wants the small one. A sample is a 1500px JPEG — forty of those is
                    // thirty megabytes to fill one screen of thumbnails, and the card is 300px.
                    thumbnail_url: p.preview_url.or(p.sample_url).map(absolute),
                    local_path: None,
                    width: p.width,
                    height: p.height,
                    colors: None,
                    tags: p
                        .tags
                        .map(|t| t.split_whitespace().take(8).map(|s| s.replace('_', " ")).collect()),
                    title: None,
                    author: p.author,
                    media_type,
                })
            })
            .collect();

        Ok(SearchResult {
            wallpapers,
            total: None,
            page,
            has_more: full_page,
            seed: None,
        })
    }
}

/// Hit the real boards: `cargo test -- --ignored`. Not in the default run because CI should not
/// fail when a third-party site has a bad afternoon.
#[cfg(test)]
mod live_api {
    use super::*;

    fn params(source: &str, query: Option<&str>) -> SearchParams {
        SearchParams {
            source: source.into(),
            query: query.map(String::from),
            page: 1,
            sorting: None,
            top_range: None,
            categories: None,
            resolution: None,
            seed: None,
        }
    }

    #[test]
    #[ignore]
    fn yandere_returns_wide_safe_wallpapers() {
        let result =
            tauri::async_runtime::block_on(MoebooruService::search(&YANDERE, &params("yandere", None))).unwrap();
        println!("yande.re: {} wallpapers", result.wallpapers.len());
        assert!(!result.wallpapers.is_empty());
        for w in &result.wallpapers {
            assert!(w.width.unwrap_or(0) >= MIN_WIDTH, "{} is too small", w.url);
            assert!(w.width >= w.height, "{} is taller than it is wide", w.url);
            assert_eq!(w.source, "yandere");
        }
        println!("  e.g. {}", result.wallpapers[0].url);
    }

    #[test]
    #[ignore]
    fn yandere_animated_moves() {
        let result = tauri::async_runtime::block_on(MoebooruService::search_animated(
            &YANDERE,
            &params("yandere_live", None),
        ))
        .unwrap();
        for w in &result.wallpapers {
            assert!(!matches!(w.media_type, MediaType::Image), "{} does not move", w.url);
        }
    }
}
