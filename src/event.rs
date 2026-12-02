//! `EloquentModelSortedEvent`.

use laravel::event::Event;
use laravel::model::Model;

/// Dispatched by [`Sortable::set_new_order`](crate::Sortable::set_new_order) after it reorders
/// the rows: PHP's `EloquentModelSortedEvent`.
///
/// ```ignore
/// #[listener]
/// async fn sorted(event: Event<EloquentModelSortedEvent>) {
///     if event.is_for::<Post>() {
///         // ...
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Event)]
pub struct EloquentModelSortedEvent {
    /// The sorted model's name, `M::META.name`: PHP's class name.
    pub model: String,
}

impl EloquentModelSortedEvent {
    /// The event for the model `M`.
    #[must_use]
    pub fn new<M: Model>() -> Self {
        Self {
            model: M::META.name.to_owned(),
        }
    }

    /// Whether the event is for the model `M`: PHP's `isFor($model)`.
    #[must_use]
    pub fn is_for<M: Model>(&self) -> bool {
        self.model == M::META.name
    }

    /// Whether the event is for the model named `name`: PHP's `isFor('App\Models\Post')`.
    #[must_use]
    pub fn is_for_name(&self, name: &str) -> bool {
        self.model == name
    }
}
