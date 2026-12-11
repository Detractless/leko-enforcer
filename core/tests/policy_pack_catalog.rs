#[test]
fn policy_pack_catalog_has_the_fifteen_packs_spoken_names_and_exemption_map() {
    use leko_core::models::{pack_exempts, policy_pack, PackKind, POLICY_PACKS};
    const HARD_SAFETY: [&str; 2] = ["nsfw", "streaming"];
    let block: Vec<(&str, &str)> = POLICY_PACKS.iter().filter(|p| p.kind == PackKind::Block).map(|p| (p.id, p.spoken)).collect();
    assert_eq!(
        block,
        vec![
            ("games", "gaming"),
            ("gambling", "gambling"),
            ("music", "music"),
            ("shopping", "shopping"),
            ("food_delivery", "food delivery"),
            ("coding", "coding"),
            ("social_media", "social media"),
            ("ai_chatbots", "AI chatbot"),
            ("manga_comics", "manga and comics"),
            ("nsfw", "adult content"),
            ("streaming", "streaming"),
        ]
    );
    let allow: Vec<(&str, &str, Vec<&str>)> =
        POLICY_PACKS.iter().filter(|p| p.kind == PackKind::Allow).map(|p| (p.id, p.spoken, p.exempts.to_vec())).collect();
    assert_eq!(
        allow,
        vec![
            ("email", "email", vec!["social_media"]),
            ("news", "news", vec!["manga_comics", "games", "music", "shopping"]),
            ("work", "work", vec!["ai_chatbots", "coding", "games", "music", "shopping", "food_delivery"]),
            ("education", "education", vec!["coding", "games", "music", "shopping", "food_delivery"]),
            ("math", "math", vec!["games", "music"]),
            ("language_arts", "language arts", vec!["games", "music"]),
        ]
    );
    assert_eq!(POLICY_PACKS.len(), 17);
    for id in ["short_video", "shorts", "tiktok", "gaming", ""].iter() {
        assert!(policy_pack(id).is_none(), "{id} must not be a pack");
    }
    for pack in POLICY_PACKS.iter() {
        assert!(!pack.spoken.contains('_') && !pack.spoken.contains('\u{2014}') && !pack.spoken.contains('\u{2013}'));
        for exempt in pack.exempts {
            assert_eq!(policy_pack(exempt).map(|p| p.kind), Some(PackKind::Block), "{exempt} must be a block pack");
            assert!(!HARD_SAFETY.contains(exempt));
        }
    }
    assert!(pack_exempts("email", "social_media"));
    assert!(!pack_exempts("email", "games"));
    assert!(!pack_exempts("games", "music"), "a block pack exempts nothing");
    assert_eq!(policy_pack("nsfw").map(|p| p.kind), Some(PackKind::Block));
    assert_eq!(policy_pack("streaming").map(|p| p.kind), Some(PackKind::Block));
    assert!(!pack_exempts("work", "nsfw") && !pack_exempts("news", "streaming"));
    assert!(POLICY_PACKS.iter().filter(|p| p.id == "gambling").all(|p| p.kind == PackKind::Block));
    assert!(POLICY_PACKS.iter().all(|p| !p.exempts.contains(&"gambling")), "gambling has no exemptions");
}
