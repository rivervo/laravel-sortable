# Sortable for Laravel Rust

`laravel-sortable` is a port of [spatie/eloquent-sortable](https://github.com/spatie/eloquent-sortable) to [Laravel Rust](https://crates.io/crates/laravel-rust). It adds sortable behaviour to a model: a new row gets the highest order number + 1, and the package gives you an `ordered` scope and methods to reorder and move rows.

> [!NOTE]
> This is a community port maintained by [Rivervo](https://github.com/rivervo). It is not an official package of Spatie. It follows spatie/eloquent-sortable **5.0.1**: the same settings, defaults, queries and event, with Rust naming. All credit for the design goes to Spatie and the package's contributors.

- [Installation](#installation)
- [Usage](#usage)
- [Settings](#settings)
- [Reordering](#reordering)
- [Moving models](#moving-models)
- [Grouping](#grouping)
- [Dispatched events](#dispatched-events)
- [Testing](#testing)
- [Differences from PHP](#differences-from-php)
- [Not yet ported (planned for a later release)](#not-yet-ported-planned-for-a-later-release)
- [License](#license)

## Installation

```shell
cargo add laravel-sortable
```

Register the service provider in `src/app.rs`, which adds the [settings](#settings) section:

```rust
use laravel_sortable::SortableServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(SortableServiceProvider);
    })
```

## Usage

Add an integer order column to the table in a migration:

```rust
table.integer("order_column");
```

Then implement `Sortable` on the model and add the hooks:

```rust
use laravel::model::{Column, model};
use laravel_sortable::Sortable;

#[model(hooks)]
pub struct Post {
    pub id: i64,
    pub title: String,
    pub order_column: i64,
}

impl Sortable for Post {
    fn order_column() -> Column<Self, i64> {
        Post::order_column
    }
}

laravel_sortable::sortable_hooks!(Post);
```

PHP sets the order number on the model's `creating` event. Here `sortable_hooks!` implements the model's `Hooks::creating` for you; a model with hooks of its own calls `laravel_sortable::creating(draft).await?` from its `creating` hook instead.

A new post gets the highest order number + 1:

```rust
let post = create!(Post { title: "Hello" }).await?; // order_column = max + 1
```

Fetch the posts in order with the `ordered` scope (`ordered_desc` for PHP's `ordered('desc')`):

```rust
let posts = Post::query().scope(Post::ordered).get().await?;
```

## Settings

`SortableConfig` is PHP's `config/eloquent-sortable.php`:

| Setting | Default | |
| --- | --- | --- |
| `sort_when_creating` | `true` | Give a new row the highest order number + 1 |
| `ignore_timestamps` | `false` | Leave `updated_at` alone in `set_new_order` |

```rust
use laravel_sortable::SortableConfig;

Application::configure()
    .with_config(|config, _| {
        config.section_mut::<SortableConfig>().ignore_timestamps = true;
    })
```

A model overrides `sort_when_creating` (PHP's `$sortable['sort_when_creating']`):

```rust
impl Sortable for Post {
    fn order_column() -> Column<Self, i64> {
        Post::order_column
    }

    fn sort_when_creating() -> bool {
        false
    }
}
```

The order column is the model's `order_column()`, PHP's `$sortable['order_column_name']`.

## Reordering

`set_new_order` gives the row with the first key order 1, the second order 2, and so on:

```rust
Post::set_new_order([3, 1, 2], 1, None).await?;
```

Start at another number, or match another column than the key:

```rust
Post::set_new_order([3, 1, 2], 10, None).await?;
Post::set_new_order_by_custom_column("uuid", ["7a…", "3c…"], 1).await?;
```

`set_new_order_using` adds a closure that changes each row's update query, PHP's `$modifyQuery`:

```rust
Post::set_new_order_using([3, 1, 2], 1, None, |query| query.filter(Post::author_id.eq(5))).await?;
```

## Moving models

```rust
post.move_order_down().await?;     // swap with the next row
post.move_order_up().await?;       // swap with the previous row
post.move_to_start().await?;       // first place, the rows before it shift down
post.move_to_end().await?;         // last place, the rows after it shift up
post.move_after(&other).await?;    // right after `other`, the rows in between shift
post.move_before(&other).await?;   // right before `other`, the rows in between shift

post.swap_order_with_model(&mut other).await?;
Post::swap_order(&mut post, &mut other).await?;

post.is_first_in_order().await?;
post.is_last_in_order().await?;
post.highest_order_number().await?;
post.lowest_order_number().await?;
```

Each method saves the model through its update, so its `updating` hook runs and `Updated` is dispatched, as PHP's `save()`. The other rows shift with a query update, as in PHP.

## Grouping

To sort within a group, such as the posts of one author, override `build_sort_query`. It receives the model, or the create that is about to insert it:

```rust
use laravel::db::Builder;
use laravel_sortable::{SortSubject, Sortable};

impl Sortable for Post {
    fn order_column() -> Column<Self, i64> {
        Post::order_column
    }

    fn build_sort_query(model: &SortSubject<'_, Self>) -> Builder<Self> {
        let author = model.get(Post::author_id).copied().unwrap_or_default();
        Post::query().filter(Post::author_id.eq(author))
    }
}
```

## Dispatched events

`set_new_order` dispatches `EloquentModelSortedEvent` after it reorders the rows:

```rust
use laravel::event::{Event, listener};
use laravel_sortable::EloquentModelSortedEvent;

#[listener]
async fn sorted(event: Event<EloquentModelSortedEvent>) {
    if event.is_for::<Post>() {
        // ...
    }
}
```

## Testing

```shell
cargo test --features sqlite
```

The tests port the PHP package's `SortableTest` where it maps, on SQLite, plus tests for grouping, a start order and `set_new_order_using`.

## Differences from PHP

- The order column is a typed `i64` column the model names with `order_column()`, instead of `$sortable['order_column_name']` with the config default `order_column`. So `SortableConfig` has no `order_column_name` setting.
- The trait's methods are async and return `laravel::Result`; the moving methods change the model in place instead of returning it.
- `build_sort_query` receives a `SortSubject` (a create or a saved model) instead of being an instance method, because a create has no model yet. `sort_query()` is the instance method.
- `EloquentModelSortedEvent::model` holds the model's `META.name` (such as `Post`) instead of the PHP class name; `is_for::<M>()` and `is_for_name("Post")` replace `isFor`.
- `ordered('desc')` is the `ordered_desc` scope.
- `set_new_order` takes keys and returns an error instead of throwing `InvalidArgumentException` for a non-array: Rust's types rule that case out.
- `move_to_start`, `move_after` and `move_before` shift only the rows between the model's old and new places, so the order numbers stay contiguous. The PHP methods shift every row before or after the target and leave a gap where the model was ([spatie/eloquent-sortable#209](https://github.com/spatie/eloquent-sortable/pull/209)). Moving a model after or before its own place changes nothing.

## Not yet ported (planned for a later release)

- Soft deletes and global scopes (`withoutGlobalScope(SoftDeletingScope)` in `setNewOrder`, the `*_with_trashed_models` tests): Laravel Rust has no soft deletes or global scopes yet.
- Order columns of other integer types than `i64`.

## License

MIT. See [LICENSE.md](LICENSE.md).
