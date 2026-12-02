//! Cleans untrusted HTML with the container's configured purifier.
//!
//! ```shell
//! PURIFIER_NOFOLLOW=true cargo run --example purify
//! ```
//!
//! In a real application the provider is registered in `src/app.rs` and handlers take
//! `Inject<Purifier>`; this example boots a minimal application and prints the results.

use laravel::Application;
use laravel_purifier::{Mode, Profile, Purifier, PurifierConfig, PurifierServiceProvider};

const INPUT: &str = concat!(
    "<h2 onclick=\"steal()\">Hello</h2>",
    "<p>Read <a href=\"https://laravel.com/rust\" target=\"_blank\">the docs</a> ",
    "<a href=\"javascript:alert(1)\">or click me</a>.</p>",
    "<script>alert(document.cookie)</script>",
    "<img src=\"https://example.com/pic.png\" onerror=\"steal()\">",
);

#[tokio::main]
async fn main() -> laravel::Result<()> {
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(PurifierServiceProvider);
        })
        .with_config(|config, _env| {
            // Profiles are code: add your own next to the presets.
            config.section_mut::<PurifierConfig>().profiles.insert(
                "teaser".to_owned(),
                Profile::strict().mode(Mode::Escape).max_length(Some(60)),
            );
        })
        .create();

    app.scope(async || {
        let purifier = laravel::resolve::<Purifier>().await?;

        println!("default   : {}", purifier.clean(INPUT));
        println!("comment   : {}", purifier.clean_with(INPUT, "comment")?);
        println!("rich-text : {}", purifier.clean_with(INPUT, "rich-text")?);
        println!("teaser    : {}", purifier.clean_with(INPUT, "teaser")?);

        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(())
}
