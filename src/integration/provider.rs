use ::laravel::config::{Config, Env};
use ::laravel::container::Registrar;
use ::laravel::foundation::ServiceProvider;

use crate::integration::config::PurifierConfig;

/// Registers the `purifier` config section, the [`Purifier`] singleton and, with the `minijinja`
/// feature, the `purify` view filter.
///
/// ```ignore
/// Application::configure().with_providers(|providers| {
///     providers.add(laravel_purifier::PurifierServiceProvider);
/// })
/// ```
///
/// Resolve the purifier anywhere with `laravel::resolve::<Purifier>().await?` or
/// `Inject<Purifier>`.
#[derive(Debug, Clone, Copy, Default)]
pub struct PurifierServiceProvider;

impl ServiceProvider for PurifierServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        #[cfg(feature = "minijinja")]
        {
            let purifier = app.config().section::<PurifierConfig>().purifier();

            // An invalid `PURIFIER_PROFILE` fails the singleton below with the real error; the
            // filter falls back to the presets so views still compile.
            let purifier = purifier.unwrap_or_default();

            app.views()
                .minijinja(move |environment| crate::integration::view::install(environment, &purifier));
        }

        app.singleton(async |app| {
            let settings = app.config().section::<PurifierConfig>();

            Ok(settings.purifier()?)
        });
    }
}
