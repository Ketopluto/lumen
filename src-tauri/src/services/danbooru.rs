use crate::models::*;
use crate::services::api_client::ApiClient;
use crate::services::booru::suggestive;
use crate::utils::url_encode;
use serde::Deserialize;

const API: &str = "https://danbooru.donmai.us/posts.json";
const PER_PAGE: u32 = 60;
const MIN_WIDTH: u32 = 1280;
const MIN_ANIMATED_WIDTH: u32 = 800;

/// Danbooru: the largest anime image board, and the one the others are mirrors of.
///
/// Without an account a search may carry **two tags**, which is the constraint the whole query
/// builder here is shaped by: one tag belongs to the person searching, so the safety filter has
/// to be the other one — and when it cannot be, the rating is filtered out of the results
/// instead. Nothing above `general` ever reaches the grid either way.
pub struct DanbooruService;

#[derive(Deserialize)]
struct Post {
    id: u64,
    image_width: Option<u32>,
    image_height: Option<u32>,
    rating: Option<String>,
    tag_string: Option<String>,
    tag_string_general: Option<String>,
    tag_string_artist: Option<String>,
    file_url: Option<String>,
    large_file_url: Option<String>,
    file_ext: Option<String>,
    #[serde(default)]
    media_asset: MediaAsset,
    #[serde(default)]
    is_banned: bool,
}

#[derive(Deserialize, Default)]
struct MediaAsset {
    #[serde(default)]
    variants: Vec<Variant>,
}

#[derive(Deserialize)]
struct Variant {
    #[serde(rename = "type")]
    kind: String,
    url: String,
}

impl Post {
    /// The grid wants a few tens of kilobytes, not the 850px sample: Danbooru publishes fitted
    /// variants of every post, so the card gets the 360px one and falls back upwards only if
    /// this post has none.
    fn thumbnail(&self) -> Option<String> {
        let variant = |want: &str| {
            self.media_asset
                .variants
                .iter()
                .find(|v| v.kind == want)
                .map(|v| v.url.clone())
        };
        variant("360x360")
            .or_else(|| variant("720x720"))
            .or_else(|| self.large_file_url.clone())
    }
}

fn media_type(ext: Option<&str>) -> MediaType {
    match ext {
        Some("gif") => MediaType::Gif,
        Some("mp4") | Some("webm") => MediaType::Video,
        _ => MediaType::Image,
    }
}

impl DanbooruService {
    pub async fn search(params: &SearchParams) -> Result<SearchResult, String> {
        Self::search_board(params, false).await
    }

    pub async fn search_animated(params: &SearchParams) -> Result<SearchResult, String> {
        Self::search_board(params, true).await
    }

    async fn search_board(params: &SearchParams, animated: bool) -> Result<SearchResult, String> {
        let page = params.page();
        let query = params
            .query()
            .map(|q| q.to_lowercase().split_whitespace().collect::<Vec<_>>().join("_"));

        // Two tags, no more. Whatever cannot be asked of the server is filtered below.
        let tags: Vec<String> = match (&query, animated) {
            (Some(q), true) => vec!["animated".into(), q.clone()],
            (Some(q), false) => vec![q.clone(), "rating:general".into()],
            (None, true) => vec!["animated".into(), "order:score".into()],
            (None, false) => vec!["rating:general".into(), "order:score".into()],
        };

        let url = format!(
            "{}?tags={}&limit={}&page={}",
            API,
            url_encode(&tags.join(" ")),
            PER_PAGE,
            page
        );
        let posts: Vec<Post> = ApiClient::get_json(&url, &[]).await?;
        let full_page = posts.len() as u32 >= PER_PAGE;

        let wallpapers = posts
            .into_iter()
            .filter(|p| !p.is_banned)
            // "general" is Danbooru's safest rating. The server was only asked for it when a tag
            // was free to spend on it, so it is always checked here.
            .filter(|p| p.rating.as_deref() == Some("g"))
            .filter(|p| !suggestive(p.tag_string.as_deref().unwrap_or_default()))
            .filter(|p| {
                let floor = if animated { MIN_ANIMATED_WIDTH } else { MIN_WIDTH };
                matches!((p.image_width, p.image_height), (Some(w), Some(h)) if w >= floor && w >= h)
            })
            .filter_map(|p| {
                let kind = media_type(p.file_ext.as_deref());
                if animated && kind == MediaType::Image {
                    return None;
                }
                let thumbnail_url = p.thumbnail();
                // An animated post must keep the original file: the sample is a still frame.
                let url = if animated {
                    p.file_url.clone()?
                } else {
                    p.file_url.clone().or_else(|| p.large_file_url.clone())?
                };
                let mut tags: Vec<String> = p
                    .tag_string_general
                    .as_deref()
                    .unwrap_or_default()
                    .split_whitespace()
                    .take(8)
                    .map(|s| s.replace('_', " "))
                    .collect();
                tags.retain(|t| !t.is_empty());
                Some(WallpaperInfo {
                    id: format!("danbooru_{}", p.id),
                    source: "danbooru".into(),
                    source_id: Some(p.id.to_string()),
                    url,
                    thumbnail_url,
                    local_path: None,
                    width: p.image_width,
                    height: p.image_height,
                    colors: None,
                    tags: Some(tags),
                    title: None,
                    author: p
                        .tag_string_artist
                        .filter(|a| !a.is_empty())
                        .map(|a| a.replace('_', " ")),
                    media_type: kind,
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
    fn danbooru_returns_general_rated_wallpapers() {
        let result = tauri::async_runtime::block_on(DanbooruService::search(&params("danbooru", None))).unwrap();
        println!("danbooru: {} wallpapers", result.wallpapers.len());
        assert!(!result.wallpapers.is_empty());
        for w in &result.wallpapers {
            assert!(w.width.unwrap_or(0) >= MIN_WIDTH, "{} is too small", w.url);
            assert!(w.thumbnail_url.is_some(), "{} has no thumbnail", w.url);
        }
        println!("  e.g. {}", result.wallpapers[0].url);
    }

    /// One user tag plus the safety tag is exactly the two a signed-out search is allowed.
    #[test]
    #[ignore]
    fn danbooru_search_with_a_tag_still_works() {
        let result =
            tauri::async_runtime::block_on(DanbooruService::search(&params("danbooru", Some("scenery")))).unwrap();
        assert!(!result.wallpapers.is_empty());
    }
}
