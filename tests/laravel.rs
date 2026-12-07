//! The Laravel Rust integration: provider, config section, container and the view filter.
#![cfg(feature = "laravel")]

use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use laravel_purifier::{Mode, Profile, Purifier, PurifierConfig, PurifierServiceProvider};

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(PurifierServiceProvider);
        })
}

#[laravel::test]
async fn the_config_section_has_the_documented_defaults() {
    let app = configure().create();
    let section = app.config().section::<PurifierConfig>().clone();

    assert_eq!(section.profile, "default");
    assert_eq!(section.mode, None);
    assert!(!section.nofollow);
    assert_eq!(section.max_length, None);
    assert!(section.profiles.is_empty());
}

#[laravel::test]
async fn the_config_section_reads_the_environment() {
    let app = configure()
        .with_envs([
            ("PURIFIER_PROFILE", "comment"),
            ("PURIFIER_MODE", "escape"),
            ("PURIFIER_NOFOLLOW", "true"),
            ("PURIFIER_MAX_LENGTH", "500"),
        ])
        .create();
    let section = app.config().section::<PurifierConfig>().clone();

    assert_eq!(section.profile, "comment");
    assert_eq!(section.mode, Some(Mode::Escape));
    assert!(section.nofollow);
    assert_eq!(section.max_length, Some(500));
}

#[laravel::test]
async fn the_purifier_is_resolved_from_the_container() -> laravel::Result<()> {
    let app = configure().create();
    let purifier = app.resolve::<Purifier>().await;

    assert_eq!(purifier.default_profile_name(), "default");
    assert_eq!(purifier.clean("<b onclick=x()>hi</b><script>x()</script>"), "<b>hi</b>");
    assert_eq!(purifier.clean_with("<i>a</i><b>b</b>", "strict")?, "<i>a</i><b>b</b>");
    assert!(purifier.clean_with("x", "nope").is_err());

    Ok(())
}

#[laravel::test]
async fn the_environment_picks_the_default_profile_and_global_switches() {
    let app = configure()
        .with_envs([
            ("PURIFIER_PROFILE", "comment"),
            ("PURIFIER_NOFOLLOW", "true"),
            ("PURIFIER_MAX_LENGTH", "30"),
        ])
        .create();
    let purifier = app.resolve::<Purifier>().await;

    assert_eq!(purifier.default_profile_name(), "comment");
    assert!(purifier.clean(&format!("<i>{}</i>", "y".repeat(100))).chars().count() <= 30);
    assert_eq!(purifier.clean("<h1>x</h1><i>y</i>"), "x<i>y</i>");
    assert_eq!(
        purifier
            .clean_with("<a href=\"https://a.test\">l</a>", "strict")
            .unwrap_or_default(),
        "l"
    );
}

#[laravel::test]
async fn profiles_defined_in_code_are_registered() {
    let app = configure()
        .with_config(|config, _| {
            let section = config.section_mut::<PurifierConfig>();

            section.profile = "blog".to_owned();
            section.profiles.insert(
                "blog".to_owned(),
                Profile::empty().tags(["p", "em"]).max_length(Some(1000)),
            );
            section.profiles.insert("strict".to_owned(), Profile::empty());
        })
        .create();
    let purifier = app.resolve::<Purifier>().await;

    assert_eq!(purifier.clean("<p>a <em>b</em> <b>c</b></p>"), "<p>a <em>b</em> c</p>");
    // A code profile replaces the preset with the same name.
    assert_eq!(purifier.clean_with("<b>x</b>", "strict").unwrap_or_default(), "x");
    // The other presets are still there.
    assert_eq!(
        purifier.clean_with("<b>x</b>", "comment").unwrap_or_default(),
        "<b>x</b>"
    );
}

#[laravel::test]
async fn the_global_switches_apply_to_code_profiles_too() {
    let app = configure()
        .with_envs([("PURIFIER_MODE", "escape")])
        .with_config(|config, _| {
            config
                .section_mut::<PurifierConfig>()
                .profiles
                .insert("mine".to_owned(), Profile::empty().tags(["b"]));
        })
        .create();
    let purifier = app.resolve::<Purifier>().await;

    assert_eq!(
        purifier.clean_with("<b>x</b><i>y</i>", "mine").unwrap_or_default(),
        "<b>x</b>&lt;i&gt;y&lt;/i&gt;"
    );
}

#[laravel::test]
async fn an_unknown_default_profile_fails_resolution() {
    let app = configure().with_envs([("PURIFIER_PROFILE", "missing")]).create();
    let section = app.config().section::<PurifierConfig>().clone();

    assert!(section.purifier().is_err());
    assert!(
        app.scope(async || laravel::resolve::<Purifier>().await.map(|_| ()))
            .await
            .is_err()
    );
}

#[laravel::test]
async fn link_rel_options_work_on_code_profiles_and_survive_the_global_switches() {
    let app = configure()
        .with_envs([("PURIFIER_NOFOLLOW", "true"), ("PURIFIER_MODE", "strip")])
        .with_config(|config, env| {
            // Hosts that depend on the environment come from the environment in code.
            let host = env.get("SITE_HOST").unwrap_or_else(|| "example.com".to_owned());

            config.section_mut::<PurifierConfig>().profiles.insert(
                "site".to_owned(),
                Profile::standard()
                    .external_link_rel(Some("noopener"))
                    .internal_hosts([host.as_str()])
                    .keep_rel(["ugc"]),
            );
        })
        .create();
    let purifier = app.resolve::<Purifier>().await;

    assert_eq!(
        purifier
            .clean_with(
                "<a href=\"https://other.test\" rel=\"ugc evil\" onclick=\"x()\">o</a><a href=\"https://example.com/x\">i</a>",
                "site"
            )
            .unwrap_or_default(),
        "<a href=\"https://other.test\" rel=\"noopener nofollow ugc\">o</a><a href=\"https://example.com/x\" rel=\"nofollow\">i</a>"
    );
}

#[cfg(feature = "minijinja")]
mod views {
    use laravel::view::view;

    use super::*;

    fn with_views() -> Application {
        configure()
            .with_views(|views, _| {
                views.namespace("purifier", concat!(env!("CARGO_MANIFEST_DIR"), "/tests/views"));
            })
            .create()
    }

    #[laravel::test(app = with_views)]
    async fn the_purify_filter_cleans_and_is_not_escaped_again() -> laravel::Result<()> {
        let html = view("purifier::demo", data! { body => "<p onclick=\"x()\">Hi <b>there</b><script>x()</script> <a href=\"https://a.test\">l</a></p>" })
            .render()?
            .into_string();

        assert!(html.contains("<div class=\"body\"><p>Hi <b>there</b> <a href=\"https://a.test\" rel=\"noopener noreferrer\">l</a></p></div>"), "{html}");
        assert!(
            html.contains("<div class=\"comment\"><p>Hi <b>there</b> <a href=\"https://a.test\" rel=\"noopener noreferrer nofollow\">l</a></p></div>"),
            "{html}"
        );
        assert!(!html.contains("script"));
        assert!(!html.contains("onclick"));

        Ok(())
    }

    fn with_site_profile() -> Application {
        configure()
            .with_config(|config, _| {
                config.section_mut::<PurifierConfig>().profiles.insert(
                    "site".to_owned(),
                    Profile::standard()
                        .external_link_rel(Some("noopener"))
                        .internal_hosts(["example.com"])
                        .keep_rel(["ugc"]),
                );
            })
            .with_views(|views, _| {
                views.namespace("purifier", concat!(env!("CARGO_MANIFEST_DIR"), "/tests/views"));
            })
            .create()
    }

    #[laravel::test(app = with_site_profile)]
    async fn the_purify_filter_uses_profiles_with_link_rel_options() -> laravel::Result<()> {
        let html = view(
            "purifier::site",
            data! { body => "<a href=\"https://other.test\" rel=\"ugc\">o</a> <a href=\"https://example.com/x\" rel=\"ugc evil\">i</a> <a href=\"/p\">p</a>" },
        )
        .render()?
        .into_string();

        assert_eq!(
            html.trim(),
            "<div class=\"site\"><a href=\"https://other.test\" rel=\"noopener ugc\">o</a> <a href=\"https://example.com/x\" rel=\"ugc\">i</a> <a href=\"/p\">p</a></div>"
        );

        Ok(())
    }

    #[laravel::test(app = with_views)]
    async fn a_missing_value_renders_empty() -> laravel::Result<()> {
        let html = view("purifier::demo", data! { body => "x" }).render()?.into_string();

        assert!(html.contains("<div class=\"missing\"></div>"), "{html}");

        Ok(())
    }

    #[laravel::test(app = with_views)]
    async fn an_unknown_profile_is_a_render_error() {
        assert!(view("purifier::broken", data! { body => "x" }).render().is_err());
    }
}

#[laravel::test]
async fn the_nofollow_switch_applies_to_every_profile() {
    let app = configure().with_envs([("PURIFIER_NOFOLLOW", "true")]).create();
    let purifier = app.resolve::<Purifier>().await;

    for profile in ["default", "comment", "rich-text"] {
        let cleaned = purifier
            .clean_with("<a href=\"https://a.test\">l</a>", profile)
            .unwrap_or_default();

        assert!(
            cleaned.contains("rel=\"noopener noreferrer nofollow\""),
            "{profile}: {cleaned}"
        );
    }
}
