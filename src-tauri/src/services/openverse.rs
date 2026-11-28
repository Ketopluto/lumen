use crate::models::*;
use crate::services::api_client::ApiClient;
use crate::utils::url_encode;
use serde::Deserialize;

const API: &str = "https://api.openverse.org/v1/images/";
/// The anonymous ceiling. Asking for more is a 401, not a truncated page.
const PER_PAGE: u32 = 20;

/// Openverse: the openly-licensed half of the web — Flickr, Wikimedia, museums and the rest,
/// behind one search. No key, and the anonymous allowance (100/minute, 1000/day) is far more
/// than one person browsing can spend.
///
/// Asked only for large, wide, non-mature images, because that is what a desktop is.
pub struct OpenverseService;

#[derive(Deserialize)]
struct Response {
    #[serde(default)]
    results: Vec<Image>,
    #[serde(default)]
    page_count: u32,
}

#[derive(Deserialize)]
struct Image {
    id: String,
    title: Option<String>,
    url: Option<String>,
    thumbnail: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    creator: Option<String>,
    license: Option<String>,
    source: Option<String>,
}

impl OpenverseService {
    pub async fn search(params: &SearchParams) -> Result<SearchResult, String> {
        let page = params.page();
        // Openverse has no "popular" ordering, so an empty box needs something to search for.
        let query = params.query().unwrap_or("landscape");
        let url = format!(
            "{}?q={}&page={}&page_size={}&size=large&aspect_ratio=wide&mature=false",
            API,
            url_encode(query),
            page,
            PER_PAGE
        );
        let response: Response = ApiClient::get_json(&url, &[]).await?;

        let wallpapers = response
            .results
            .into_iter()
            .filter(|image| matches!((image.width, image.height), (Some(w), Some(h)) if w >= 1280 && w > h))
            .filter_map(|image| {
                Some(WallpaperInfo {
                    id: format!("openverse_{}", image.id),
                    source: "openverse".into(),
                    source_id: Some(image.id),
                    url: image.url?,
                    thumbnail_url: image.thumbnail,
                    local_path: None,
                    width: image.width,
                    height: image.height,
                    colors: None,
                    // The licence is the one tag that matters here: these are reusable images,
                    // and the grid is where someone would want to see that.
                    tags: Some(
                        [image.license.map(|l| l.to_uppercase()), image.source]
                            .into_iter()
                            .flatten()
                            .collect(),
                    ),
                    title: image.title,
                    author: image.creator,
                    media_type: MediaType::Image,
                })
            })
            .collect();

        Ok(SearchResult {
            wallpapers,
            total: None,
            page,
            has_more: page < response.page_count,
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
    fn openverse_returns_wide_large_images() {
        let result =
            tauri::async_runtime::block_on(OpenverseService::search(&params("openverse", Some("mountain")))).unwrap();
        println!("openverse: {} wallpapers", result.wallpapers.len());
        assert!(!result.wallpapers.is_empty());
        for w in &result.wallpapers {
            assert!(w.width.unwrap_or(0) >= 1280, "{} is too small", w.url);
        }
        println!("  e.g. {}", result.wallpapers[0].url);
    }
}
