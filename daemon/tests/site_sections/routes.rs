//! AC-012: the route reader names YouTube, Reddit and X routes and nothing else.

use leko_daemon::site_routes::{route_of, RouteKind, Site, SiteRoute};

fn route(site: Site, kind: RouteKind, name: Option<&str>) -> Option<SiteRoute> {
    Some(SiteRoute { site, kind, name: name.map(String::from) })
}

pub fn check() {
    use RouteKind::*;
    let cases: &[(&str, Option<SiteRoute>)] = &[
        ("https://www.youtube.com/", route(Site::YouTube, Home, None)),
        ("https://youtube.com", route(Site::YouTube, Home, None)),
        ("https://www.youtube.com/watch?v=abc&t=4s", route(Site::YouTube, Watch, None)),
        ("https://m.youtube.com/watch?v=abc", route(Site::YouTube, Watch, None)),
        ("https://music.youtube.com/watch?v=abc", route(Site::YouTube, Watch, None)),
        ("https://youtu.be/abc?si=x", route(Site::YouTube, Watch, None)),
        ("https://m.youtube.com/shorts/xyz", route(Site::YouTube, Shorts, None)),
        ("https://www.YouTube.com/SHORTS/xyz/", route(Site::YouTube, Shorts, None)),
        ("https://www.youtube.com/results?search_query=rust", route(Site::YouTube, Search, None)),
        ("https://www.youtube.com/@SomeChannel/videos", route(Site::YouTube, Channel, Some("somechannel"))),
        ("https://www.youtube.com/channel/UC123", route(Site::YouTube, Channel, Some("uc123"))),
        ("https://www.reddit.com/", route(Site::Reddit, Home, None)),
        ("https://old.reddit.com/r/NBA/", route(Site::Reddit, Subreddit, Some("nba"))),
        ("https://www.reddit.com/r/nba?sort=new", route(Site::Reddit, Subreddit, Some("nba"))),
        ("https://old.reddit.com/r/NBA/comments/123/title/", route(Site::Reddit, Post, Some("nba"))),
        ("https://www.reddit.com/search/?q=rust", route(Site::Reddit, Search, None)),
        ("https://x.com/home", route(Site::X, Home, None)),
        ("https://x.com", route(Site::X, Home, None)),
        ("https://twitter.com/Explore/", route(Site::X, Explore, None)),
        ("https://mobile.twitter.com/SomeOne", route(Site::X, Profile, Some("someone"))),
        ("https://x.com/someone/status/1234567", route(Site::X, Status, Some("someone"))),
        ("https://example.com/shorts/xyz", None),
        ("https://notyoutube.com/watch?v=1", None),
        ("https://news.ycombinator.com/item?id=1", None),
        ("not a url at all", None),
        ("https://x.com/settings/account", None),
    ];
    for (url, want) in cases {
        assert_eq!(&route_of(url), want, "{url}");
    }
    assert_eq!(route_of("https://youtube.com/shorts/a"), route_of("https://youtube.com/shorts/a/?feature=share"));
    assert_eq!(route_of("https://x.com/explore").unwrap().label(), "x/explore");
    assert_eq!(route_of("https://old.reddit.com/r/NBA/comments/1").unwrap().label(), "reddit/post/nba");
}
