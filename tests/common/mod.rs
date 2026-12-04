#![allow(dead_code)]

use laravel::db::Builder;
use laravel::model::{Column, create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel_sortable::{SortSubject, Sortable, SortableConfig};

laravel::db::migrations!(fn migrations = "tests/database/migrations");

fn configure() -> laravel::foundation::ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("DATABASE_URL", "sqlite::memory:")])
        .with_providers(|providers| {
            providers.add(laravel_sortable::SortableServiceProvider);
        })
        .with_migrations(migrations())
        .refresh_database()
}

pub fn create() -> Application {
    configure().create()
}

pub fn create_ignoring_timestamps() -> Application {
    configure()
        .with_config(|config, _| {
            config.section_mut::<SortableConfig>().ignore_timestamps = true;
        })
        .create()
}

pub fn create_without_sorting() -> Application {
    configure()
        .with_config(|config, _| {
            config.section_mut::<SortableConfig>().sort_when_creating = false;
        })
        .create()
}

/// PHP's `Dummy`.
#[model(table = "dummies", hooks)]
pub struct Dummy {
    pub id: i32,
    pub name: String,
    pub custom_column_sort: String,
    pub order_column: i64,
}

impl Sortable for Dummy {
    fn order_column() -> Column<Self, i64> {
        Dummy::order_column
    }
}

laravel_sortable::sortable_hooks!(Dummy);

/// PHP's `DummyWithTimestamps`.
#[model(table = "dummies", hooks)]
pub struct DummyWithTimestamps {
    pub id: i32,
    pub name: String,
    pub custom_column_sort: String,
    pub order_column: i64,
    pub updated_at: Option<Timestamp>,
}

impl Sortable for DummyWithTimestamps {
    fn order_column() -> Column<Self, i64> {
        DummyWithTimestamps::order_column
    }
}

laravel_sortable::sortable_hooks!(DummyWithTimestamps);

/// `$sortable = ['sort_when_creating' => false]`.
#[model(table = "dummies", hooks)]
pub struct DummyNotSortedWhenCreating {
    pub id: i32,
    pub name: String,
    pub custom_column_sort: String,
    pub order_column: i64,
}

impl Sortable for DummyNotSortedWhenCreating {
    fn order_column() -> Column<Self, i64> {
        DummyNotSortedWhenCreating::order_column
    }

    fn sort_when_creating() -> bool {
        false
    }
}

laravel_sortable::sortable_hooks!(DummyNotSortedWhenCreating);

/// A model sorted within its list: `buildSortQuery` filtered by a parent.
#[model(table = "dummies", hooks)]
pub struct ListItem {
    pub id: i32,
    pub name: String,
    pub custom_column_sort: String,
    pub order_column: i64,
    pub list_id: Option<i32>,
}

impl Sortable for ListItem {
    fn order_column() -> Column<Self, i64> {
        ListItem::order_column
    }

    fn build_sort_query(model: &SortSubject<'_, Self>) -> Builder<Self> {
        let list = model.get(ListItem::list_id).copied().flatten();
        ListItem::query().filter(ListItem::list_id.eq(list))
    }
}

laravel_sortable::sortable_hooks!(ListItem);

/// PHP's `setUpDatabase`: twenty dummies named 1 to 20.
pub async fn seed() -> laravel::Result<()> {
    for i in 1..=20 {
        create!(Dummy {
            name: i.to_string(),
            custom_column_sort: format!("sort-{}", (i * 7) % 20),
        })
        .await?;
    }
    Ok(())
}

/// A fixed shuffle of `values`, in place of PHP's `shuffle()`.
pub fn shuffle<T: Clone>(values: &[T]) -> Vec<T> {
    let mut shuffled: Vec<T> = values.iter().rev().cloned().collect();
    shuffled.rotate_left(values.len() / 3);
    shuffled
}
