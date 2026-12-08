use super::*;

#[test]
fn reported_shop_editions_match_each_role_in_store_order() {
    for row in include_str!("../../test/reported-shop-editions.tsv").lines() {
        let mut fields = row.splitn(3, '\t');
        let item = fields.next().unwrap();
        let expected = fields.next().unwrap().split('|').collect::<Vec<_>>();
        let variations = fields.next().unwrap().split('|');
        let description = if item == "8251512" {
            "【対応アバター】\n■「マヌカ」\nhttps://booth.pm/ja/items/5058077\n【対応予定】\n・SiroinoSotai\n♡　ShapeKey 　♡\n・マヌカ/manuka"
        } else {
            ""
        };
        assert_eq!(
            extract(None, description, std::iter::empty(), variations),
            expected,
            "{item}"
        );
    }
    assert!(catalog::edition("Lime & Plum - ライム & しなの").is_none());
    assert!(catalog::edition("Lime & Plum - ライム").is_none());
}

#[test]
fn unknown_model_with_matching_edition_and_unrelated_option() {
    let description = "☆アバター対応\n・オリジナル3Dモデル「フィクション」-Silver Fox-\nhttps://booth.pm/items/999999999";
    assert_eq!(
        extract(
            None,
            description,
            std::iter::empty(),
            ["Silver Fox", "Full Pack", "Mint accessory"].into_iter()
        ),
        ["Silver fox"]
    );
    assert!(catalog::edition("Salt shipping").is_none());
    assert_eq!(
        extract(None, description, std::iter::empty(), std::iter::empty()),
        ["Silver fox"]
    );
    assert!(catalog::linked("4168378", "オリジナル3Dモデル").is_none());
}

#[test]
fn requested_capitalization_applies_to_author_spellings_and_deduplication() {
    assert_eq!(
        extract(
            None,
            "対応モデル\nイチゴ / ICHIGO\nイチゴ / ichigo\n輝夜 / kaguya\nクマリ / KUMALY\nマヌカ / MANUKA",
            ["Ichigo", "Kaguya対応", "Kumaly"].into_iter(),
            ["イチゴ", "KAGUYA", "kumaly"].into_iter()
        ),
        ["Ichigo", "Kaguya", "Kumaly", "Manuka"]
    );
}

#[test]
fn inline_and_author_spelling() {
    let html = "<section class='shop__text'><h2>対応モデル</h2><p>マヌカ / MANUKA<br>舞夜 / Maya</p></section>";
    assert_eq!(
        extract(
            Some(html),
            "Supported Avatars: マヌカ, Azur\nPhoto credits\nLime",
            ["ライム", "マヌカ用"].into_iter(),
            std::iter::empty()
        ),
        ["Manuka", "Maya", "Azur"]
    );
}

#[test]
fn linked_models_with_shape_key_sublists_and_prefixed_sale_options() {
    let description = "☆対応アバター\nミルティナVer1.01.1(https://booth.pm/ja/items/6538026)\n-Shapekey\n-Belly_Big\n-Corset\nしなの(https://booth.pm/ja/items/6106863)\n-Shape Keys:\n-NewParameter";
    let options = [
        "SCB Fullset-フルセットVer",
        "SCB Nagi-凪Ver",
        "SCB Milfy/Eku-ミルフィ/エクVer",
        "SCB Kaguya‐輝夜/rurune-ルルネ/mizuki-瑞希Ver",
    ];
    assert_eq!(
        extract(
            None,
            description,
            ["凪", "エク"].into_iter(),
            options.into_iter()
        ),
        [
            "Nagi", "Milfy", "Eku", "Kaguya", "Rurune", "Mizuki", "Milltina", "Shinano"
        ]
    );
    assert!(catalog::edition("SCB Nagi-しなのVer").is_none());
    assert!(
        extract(
            None,
            "",
            std::iter::empty(),
            ["Red", "Mint", "Blue"].into_iter()
        )
        .is_empty()
    );
}

#[test]
fn versioned_sale_options_take_precedence_over_description_order() {
    let names = extract(
        None,
        "対応モデル: しなの, ミルティナ",
        ["マヌカ"].into_iter(),
        [
            "Weapon [Free]",
            "Hair",
            "Milltina 1.1 [No Hair]",
            "Shinano 1.0 [No Hair]",
        ]
        .into_iter(),
    );
    assert_eq!(names, ["Milltina", "Shinano"]);
}

#[test]
fn purchase_options_lead_and_weak_description_and_tag_matches_do_not_expand_them() {
    let text = "対応モデル\n・Milltina\n・MeshData\n・しなの / Shinano\n・Maya (未対応)";
    assert_eq!(
        extract(
            None,
            text,
            ["ライム"].into_iter(),
            ["Full Pack", "Kaguya & Rurune", "Milltina", "Maya"].into_iter()
        ),
        ["Kaguya", "Rurune", "Milltina", "Shinano"]
    );
}

#[test]
fn kirke_prefers_the_sellers_spelling_for_the_linked_mao_model() {
    let description = "対応アバター\nMao ( 真央 )\nhttps://booth.pm/ja/items/6846646";
    for label in ["Mao ( 真央 )", "真央"] {
        assert_eq!(
            extract(None, description, ["mao"].into_iter(), [label].into_iter()),
            ["Mao"]
        );
    }
    let both = format!("{description}\nマオ / Mao\nhttps://booth.pm/ja/items/5862767");
    let names = extract(
        None,
        &both,
        std::iter::empty(),
        ["Mao ( 真央 )", "マオ"].into_iter(),
    );
    assert_eq!(
        names.into_iter().collect::<HashSet<_>>(),
        HashSet::from(["Mao".to_owned(), "mao".to_owned()])
    );
}

#[test]
fn unrecognized_model_title_keeps_the_support_section_open() {
    let text = "✦対応アバター\n【オリジナル3Dモデル】未登録\nhttps://booth.pm/items/999999999\n【オリジナル3Dモデル】Tomino『トミノ』\nhttps://booth.pm/items/4930449\nオリジナル3Dモデル「しなの」\nhttps://booth.pm/items/6106863\n【利用規約】\nLicense";
    assert_eq!(
        extract(None, text, std::iter::empty(), std::iter::empty()),
        ["Tomino", "Shinano"]
    );
}

#[test]
fn sale_prefix_is_ignored_for_model_editions_and_bundles() {
    assert_eq!(
        extract(
            None,
            "",
            ["ウルキ"].into_iter(),
            [
                "🎁SALE🎁 FullPack 15アバター対応",
                "🖤SALE🖤 Kaguya & Rurune",
                "🖤SALE🖤 Chocolat & Plum",
                "🖤SALE🖤 Uruki"
            ]
            .into_iter()
        ),
        ["Kaguya", "Rurune", "Chocolat", "Plum", "Uruki"]
    );
    assert!(catalog::edition("Salesman").is_none());
}

#[test]
fn decorated_terms_end_the_model_list() {
    let description = "◆対応アバター\n・Paryi様製作\n真央-mao-\nhttps://booth.pm/ja/items/6846646\nりりか-ririka-\nhttps://booth.pm/ja/items/6373683\n邪竜メルヴィ -Melvii-\nhttps://booth.pm/ja/items/8727844\n◆利用規約\n〇caution〇\n・Importing liltoonshader.\n・Texture only sold.\n・Use for NFT.";
    assert_eq!(
        extract(
            None,
            description,
            ["真央", "りりか", "Melvii"].into_iter(),
            ["Full Set", "Mao Ririka", "Melvii"].into_iter()
        ),
        ["mao", "Ririka", "Melvii"]
    );
}

#[test]
fn notes_and_exclusions() {
    let text = "対応アバター\n・しなの / Shinano\n・マヌカ (手のみ)\n・Mio (対応予定)\n・Sana\n※未対応\n・Unknown（手のみ）\n撮影モデル\n・Maya";
    assert_eq!(
        extract(None, text, ["しなの対応"].into_iter(), std::iter::empty()),
        ["Shinano", "Manuka", "Unknown"]
    );
}

#[test]
fn oteage_sister_sale_options() {
    let options = [
        "フルセット",
        "愛莉",
        "しなの",
        "ミルティナ",
        "ミルフィ",
        "くまり",
        "ルルネ輝夜瑞希",
        "シフォンショコラライムプラム",
        "さんぷらすうの",
        "いちご",
        "こごみ",
    ];
    let tags = [
        "いちご",
        "衣装",
        "しなの",
        "瑞希",
        "輝夜",
        "愛莉",
        "シフォン",
        "プラム",
        "milfy",
        "ルルネ",
        "さんぷらすうの",
        "こごみ",
    ];
    assert_eq!(
        extract(None, "", tags.into_iter(), options.into_iter()),
        [
            "Airi", "Shinano", "Milltina", "Milfy", "Kumaly", "Rurune", "Kaguya", "Mizuki",
            "Chiffon", "Chocolat", "Lime", "Plum", "3+1", "Ichigo", "Kogomi"
        ]
    );
    assert!(catalog::edition("ルルネ輝夜用手袋").is_none());
    assert!(catalog::edition("LimePlum").is_none());
    assert_eq!(
        extract(
            None,
            "特記\n３＋１（さん↑ぷらす→うの↑）\nhttps://booth.pm/ja/items/6727787\nこごみ\nhttps://booth.pm/ja/items/8779825",
            std::iter::empty(),
            ["3+1", "123", "Full set"].into_iter()
        ),
        ["3+1"]
    );
}

#[test]
fn wishlist_multilingual_sale_options() {
    let names = extract(
        None,
        "",
        ["Wendy対応", "ミルフィ"].into_iter(),
        [
            "Full pack",
            "ウェンディ - Wendy",
            "ミルフィ(Milfy) + えく (Eku)",
            "りる専用",
            "プラム - Pium",
            "しお用",
            "くまり用",
        ]
        .into_iter(),
    );
    assert_eq!(
        names,
        ["Wendy", "Milfy", "Eku", "RIRU", "Plum", "Sio", "Kumaly"]
    );
}

#[test]
fn wishlist_shared_listing_and_feature_notes() {
    let text = "対応アバター\n【レティニア】\nhttps://booth.pm/zh-cn/items/6517448\n【レティニエッタ】\nhttps://booth.pm/ja/items/6517448\n森羅 / Shinra\n森羅のブレストフラットは胸揺れ非対応です";
    assert_eq!(
        extract(None, text, std::iter::empty(), std::iter::empty()),
        ["Retinia", "Retinietta", "Shinra"]
    );
    assert!(catalog::linked("6517448", "アバター").is_none());
}

#[test]
fn reads_models_from_html_support_sections() {
    let html = r#"<section class="shop__text"><h2>対応アバター</h2><p>しなの / Shinano<br>マヌカ / Manuka</p></section>"#;
    assert_eq!(
        extract(Some(html), "", std::iter::empty(), std::iter::empty()),
        ["Shinano", "Manuka"]
    );
}
