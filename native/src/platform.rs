use crate::{
    extract::{self, Post},
    facebook,
    net::{Url, PAGES},
    Error, Result,
};
use std::sync::Arc;

enum Platform {
    ShortVideo,
    Facebook,
}

pub fn analyze(text: &str, hd_lookup: bool) -> Result<Arc<Post>> {
    for (i, _) in text.match_indices("https://") {
        let url = text[i..]
            .split(|c: char| c.is_whitespace() || "<>\"'，。！？、【】（）".contains(c))
            .next()
            .unwrap_or("")
            .trim_end_matches(|c: char| ".,!?);:]}…".contains(c));
        let kind = if Url::parse(url, PAGES).is_ok() {
            Platform::ShortVideo
        } else if Url::parse(url, facebook::PAGES).is_ok() {
            Platform::Facebook
        } else {
            continue;
        };
        return match kind {
            Platform::ShortVideo => extract::analyze(url, hd_lookup),
            Platform::Facebook => facebook::analyze(url),
        };
    }
    Err(Error::new(
        422,
        "Hãy dán link bài đăng Facebook, TikTok hoặc Douyin.",
    ))
}
