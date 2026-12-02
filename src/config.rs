//! The package's settings: `config/eloquent-sortable.php`.

use laravel::config::Section;

/// The package's settings: `config/eloquent-sortable.php`. A model overrides
/// `sort_when_creating` with [`Sortable::sort_when_creating`](crate::Sortable::sort_when_creating).
///
/// ```ignore
/// Application::configure()
///     .with_config(|config, _| {
///         config.section_mut::<SortableConfig>().ignore_timestamps = true;
///     })
/// ```
#[derive(Debug, Clone, Section)]
pub struct SortableConfig {
    /// Give a new model the highest order number + 1 when it is created: `sort_when_creating`.
    #[section(default = true)]
    pub sort_when_creating: bool,

    /// Leave `updated_at` alone in [`Sortable::set_new_order`](crate::Sortable::set_new_order):
    /// `ignore_timestamps`.
    #[section(default = false)]
    pub ignore_timestamps: bool,
}

/// The application's settings, or the defaults when the provider isn't registered or no
/// application is running.
pub(crate) fn current() -> SortableConfig {
    if laravel::context::Context::current().is_none() {
        return SortableConfig::default();
    }

    laravel::config().get::<SortableConfig>().cloned().unwrap_or_default()
}
