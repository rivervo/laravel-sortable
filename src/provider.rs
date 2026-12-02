//! The service provider: PHP's `EloquentSortableServiceProvider`, which merges
//! `config/eloquent-sortable.php`.

use laravel::config::{Config, Env};
use laravel::foundation::ServiceProvider;

/// Registers the [`SortableConfig`](crate::SortableConfig) section:
///
/// ```ignore
/// Application::configure()
///     .with_providers(|providers| {
///         providers.add(laravel_sortable::SortableServiceProvider);
///     })
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct SortableServiceProvider;

impl ServiceProvider for SortableServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }
}
