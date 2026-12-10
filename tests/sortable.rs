//! A port of the PHP package's `SortableTest`, where it maps. Soft deletes and global scopes
//! aren't ported (see the README).

mod common;

use common::*;
use laravel::event;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_sortable::{EloquentModelSortedEvent, Sortable};

async fn find(id: i32) -> laravel::Result<Dummy> {
    Dummy::find_or_fail(id).await
}

async fn ordered_ids() -> laravel::Result<Vec<i32>> {
    Dummy::query().order_by(Dummy::order_column).pluck(Dummy::id).await
}

#[laravel::test(app = create)]
async fn it_sets_the_order_column_on_creation(_app: Application) -> laravel::Result<()> {
    seed().await?;
    for dummy in Dummy::all().await? {
        assert_eq!(dummy.name, dummy.order_column.to_string());
    }
    Ok(())
}

#[laravel::test(app = create)]
async fn it_can_get_the_highest_order_number(_app: Application) -> laravel::Result<()> {
    seed().await?;
    let count = Dummy::query().count().await?;
    assert_eq!(
        i64::try_from(count).unwrap(),
        find(1).await?.highest_order_number().await?
    );
    Ok(())
}

#[laravel::test(app = create)]
async fn it_can_set_a_new_order(_app: Application) -> laravel::Result<()> {
    seed().await?;
    let events = event::fake().only::<EloquentModelSortedEvent>();
    let new_order = shuffle(&Dummy::query().pluck(Dummy::id).await?);

    Dummy::set_new_order(new_order.clone(), 1, None).await?;

    assert_eq!(ordered_ids().await?, new_order);
    events.assert_dispatched_where::<EloquentModelSortedEvent>(|event| event.is_for::<Dummy>());
    events.assert_dispatched_where::<EloquentModelSortedEvent>(|event| event.is_for_name("Dummy"));
    Ok(())
}

#[laravel::test(app = create)]
async fn it_can_set_a_new_order_with_a_start_order(_app: Application) -> laravel::Result<()> {
    seed().await?;
    let new_order = shuffle(&Dummy::query().pluck(Dummy::id).await?);

    Dummy::set_new_order(new_order.clone(), 10, None).await?;

    assert_eq!(ordered_ids().await?, new_order);
    let lowest = Dummy::query().min::<i64>(Dummy::order_column).await?;
    assert_eq!(lowest, Some(10));
    Ok(())
}

/// Sets every `updated_at` to a day ago and returns it as the database stores it.
async fn stamp_everything() -> laravel::Result<Option<laravel::time::Timestamp>> {
    let old = laravel::now().minus(1.days()).timestamp();
    DummyWithTimestamps::query().update().updated_at(Some(old)).await?;
    Ok(DummyWithTimestamps::find_or_fail(1).await?.updated_at)
}

#[laravel::test(app = create)]
async fn it_can_touch_timestamps_when_setting_a_new_order(_app: Application) -> laravel::Result<()> {
    seed().await?;
    let old = stamp_everything().await?;
    let new_order = shuffle(&DummyWithTimestamps::query().pluck(DummyWithTimestamps::id).await?);

    DummyWithTimestamps::set_new_order(new_order, 1, None).await?;

    for dummy in DummyWithTimestamps::all().await? {
        assert_ne!(dummy.updated_at, old);
    }
    Ok(())
}

#[laravel::test(app = create_ignoring_timestamps)]
async fn it_can_set_a_new_order_without_touching_timestamps(_app: Application) -> laravel::Result<()> {
    seed().await?;
    let old = stamp_everything().await?;
    let new_order = shuffle(&DummyWithTimestamps::query().pluck(DummyWithTimestamps::id).await?);

    DummyWithTimestamps::set_new_order(new_order.clone(), 1, None).await?;

    let ids = DummyWithTimestamps::query()
        .order_by(DummyWithTimestamps::order_column)
        .pluck(DummyWithTimestamps::id)
        .await?;
    assert_eq!(ids, new_order);
    for dummy in DummyWithTimestamps::all().await? {
        assert_eq!(dummy.updated_at, old);
    }
    Ok(())
}

#[laravel::test(app = create)]
async fn it_can_set_a_new_order_by_custom_column(_app: Application) -> laravel::Result<()> {
    seed().await?;
    let new_order = shuffle(&Dummy::query().pluck(Dummy::custom_column_sort).await?);

    Dummy::set_new_order_by_custom_column("custom_column_sort", new_order.clone(), 1).await?;

    let sorted = Dummy::query()
        .order_by(Dummy::order_column)
        .pluck(Dummy::custom_column_sort)
        .await?;
    assert_eq!(sorted, new_order);
    Ok(())
}

#[laravel::test(app = create)]
async fn it_can_set_a_new_order_with_a_modified_query(_app: Application) -> laravel::Result<()> {
    seed().await?;
    Dummy::set_new_order_using([1, 2, 3], 100, None, |query| query.filter(Dummy::id.ne(2))).await?;

    assert_eq!(find(1).await?.order_column, 100);
    assert_eq!(find(2).await?.order_column, 2);
    assert_eq!(find(3).await?.order_column, 102);
    Ok(())
}

#[laravel::test(app = create)]
async fn it_will_determine_to_sort_when_creating_by_default(_app: Application) -> laravel::Result<()> {
    assert!(Dummy::sort_when_creating());
    Ok(())
}

#[laravel::test(app = create_without_sorting)]
async fn it_can_use_the_sort_when_creating_config(_app: Application) -> laravel::Result<()> {
    assert!(!Dummy::sort_when_creating());
    let dummy = create!(Dummy {
        name: "x",
        custom_column_sort: "x",
        order_column: 7,
    })
    .await?;
    assert_eq!(dummy.order_column, 7);
    Ok(())
}

#[laravel::test(app = create)]
async fn it_will_respect_the_sort_when_creating_setting(_app: Application) -> laravel::Result<()> {
    seed().await?;
    assert!(!DummyNotSortedWhenCreating::sort_when_creating());
    let dummy = create!(DummyNotSortedWhenCreating {
        name: "x",
        custom_column_sort: "x",
        order_column: 0,
    })
    .await?;
    assert_eq!(dummy.order_column, 0);
    Ok(())
}

#[laravel::test(app = create)]
async fn it_provides_an_ordered_scope(_app: Application) -> laravel::Result<()> {
    seed().await?;
    Dummy::set_new_order(shuffle(&Dummy::query().pluck(Dummy::id).await?), 1, None).await?;

    let orders = Dummy::query().scope(Dummy::ordered).pluck(Dummy::order_column).await?;
    assert_eq!(orders, (1..=20).collect::<Vec<i64>>());
    let orders = Dummy::query()
        .scope(Dummy::ordered_desc)
        .pluck(Dummy::order_column)
        .await?;
    assert_eq!(orders, (1..=20).rev().collect::<Vec<i64>>());
    Ok(())
}

async fn new_dummy() -> laravel::Result<Dummy> {
    create!(Dummy {
        name: "New dummy",
        custom_column_sort: "new",
    })
    .await
}

#[laravel::test(app = create)]
async fn it_can_move_after(_app: Application) -> laravel::Result<()> {
    seed().await?;
    let first = find(3).await?;
    let mut new = new_dummy().await?;

    new.move_after(&first).await?;

    assert_eq!(new.fresh().await?.unwrap().order_column, 4);
    assert_eq!(find(4).await?.order_column, 5);
    Ok(())
}

#[laravel::test(app = create)]
async fn it_can_move_before(_app: Application) -> laravel::Result<()> {
    seed().await?;
    let first = find(4).await?;
    let mut new = new_dummy().await?;

    new.move_before(&first).await?;

    assert_eq!(new.fresh().await?.unwrap().order_column, 4);
    assert_eq!(find(4).await?.order_column, 5);
    Ok(())
}

#[laravel::test(app = create)]
async fn it_can_move_the_order_down(_app: Application) -> laravel::Result<()> {
    seed().await?;
    let mut first = find(3).await?;
    assert_eq!(first.order_column, 3);
    assert_eq!(find(4).await?.order_column, 4);

    first.move_order_down().await?;

    assert_eq!(first.order_column, 4);
    assert_eq!(find(3).await?.order_column, 4);
    assert_eq!(find(4).await?.order_column, 3);
    Ok(())
}

#[laravel::test(app = create)]
async fn it_will_not_fail_when_it_cant_move_the_order_down(_app: Application) -> laravel::Result<()> {
    seed().await?;
    let mut last = find(20).await?;
    assert_eq!(last.order_column, 20);

    last.move_order_down().await?;

    assert_eq!(last.order_column, 20);
    assert_eq!(find(20).await?.order_column, 20);
    Ok(())
}

#[laravel::test(app = create)]
async fn it_can_move_the_order_up(_app: Application) -> laravel::Result<()> {
    seed().await?;
    let mut second = find(4).await?;

    second.move_order_up().await?;

    assert_eq!(second.order_column, 3);
    assert_eq!(find(3).await?.order_column, 4);
    assert_eq!(find(4).await?.order_column, 3);
    Ok(())
}

#[laravel::test(app = create)]
async fn it_will_not_break_when_it_cant_move_the_order_up(_app: Application) -> laravel::Result<()> {
    seed().await?;
    let mut first = find(1).await?;
    assert_eq!(first.order_column, 1);

    first.move_order_up().await?;

    assert_eq!(find(1).await?.order_column, 1);
    Ok(())
}

#[laravel::test(app = create)]
async fn it_can_swap_the_position_of_two_given_models(_app: Application) -> laravel::Result<()> {
    seed().await?;
    let mut first = find(3).await?;
    let mut second = find(4).await?;

    Dummy::swap_order(&mut first, &mut second).await?;

    assert_eq!(first.order_column, 4);
    assert_eq!(second.order_column, 3);
    assert_eq!(find(3).await?.order_column, 4);
    assert_eq!(find(4).await?.order_column, 3);
    Ok(())
}

#[laravel::test(app = create)]
async fn it_can_swap_itself_with_another_model(_app: Application) -> laravel::Result<()> {
    seed().await?;
    let mut first = find(3).await?;
    let mut second = find(4).await?;

    first.swap_order_with_model(&mut second).await?;

    assert_eq!(first.order_column, 4);
    assert_eq!(second.order_column, 3);
    Ok(())
}

async fn others(position: i32) -> laravel::Result<Vec<(i32, i64)>> {
    let others = Dummy::query()
        .filter(Dummy::id.ne(position))
        .order_by(Dummy::id)
        .get()
        .await?;
    Ok(others.into_iter().map(|dummy| (dummy.id, dummy.order_column)).collect())
}

#[laravel::test(app = create)]
async fn it_can_move_a_model_to_the_first_place(_app: Application) -> laravel::Result<()> {
    seed().await?;
    let position = 3;
    let old = others(position).await?;
    let mut model = find(position).await?;
    assert_eq!(model.order_column, 3);

    model.move_to_start().await?;

    assert_eq!(model.order_column, 1);
    for ((id, old_order), (new_id, new_order)) in old.into_iter().zip(others(position).await?) {
        assert_eq!(id, new_id);
        if old_order < i64::from(position) {
            assert_eq!(old_order + 1, new_order);
        } else {
            assert_eq!(old_order, new_order);
        }
    }
    Ok(())
}

#[laravel::test(app = create)]
async fn it_can_move_a_model_to_the_last_place(_app: Application) -> laravel::Result<()> {
    seed().await?;
    let position = 3;
    let old = others(position).await?;
    let mut model = find(position).await?;
    assert_ne!(model.order_column, 20);

    model.move_to_end().await?;

    assert_eq!(model.order_column, 20);
    for ((_, old_order), (_, new_order)) in old.into_iter().zip(others(position).await?) {
        if old_order > i64::from(position) {
            assert_eq!(old_order - 1, new_order);
        } else {
            assert_eq!(old_order, new_order);
        }
    }
    Ok(())
}

#[laravel::test(app = create)]
async fn it_can_tell_if_element_is_first_in_order(_app: Application) -> laravel::Result<()> {
    seed().await?;
    let models = Dummy::query().scope(Dummy::ordered).get().await?;
    assert!(models[0].is_first_in_order().await?);
    assert!(!models[1].is_first_in_order().await?);
    Ok(())
}

#[laravel::test(app = create)]
async fn it_can_tell_if_element_is_last_in_order(_app: Application) -> laravel::Result<()> {
    seed().await?;
    let models = Dummy::query().scope(Dummy::ordered).get().await?;
    assert!(models[models.len() - 1].is_last_in_order().await?);
    assert!(!models[models.len() - 2].is_last_in_order().await?);
    Ok(())
}

async fn list_item(list: i32, name: &str) -> laravel::Result<ListItem> {
    create!(ListItem {
        name: name,
        custom_column_sort: name,
        list_id: list,
    })
    .await
}

#[laravel::test(app = create)]
async fn it_sorts_within_the_sort_query(_app: Application) -> laravel::Result<()> {
    let a1 = list_item(1, "a1").await?;
    let b1 = list_item(2, "b1").await?;
    let mut a2 = list_item(1, "a2").await?;
    let b2 = list_item(2, "b2").await?;
    let a3 = list_item(1, "a3").await?;

    assert_eq!([a1.order_column, a2.order_column, a3.order_column], [1, 2, 3]);
    assert_eq!([b1.order_column, b2.order_column], [1, 2]);
    assert!(b2.is_last_in_order().await?);

    a2.move_to_end().await?;

    assert_eq!(a2.order_column, 3);
    assert_eq!(a3.fresh().await?.unwrap().order_column, 2);
    assert_eq!(b2.fresh().await?.unwrap().order_column, 2);
    Ok(())
}

/// Asserts the rows' ids in order, and that their order numbers run 1, 2, 3… without gaps.
async fn assert_order(ids: &[i32]) -> laravel::Result<()> {
    let ordered = Dummy::query().scope(Dummy::ordered).get().await?;
    let actual: Vec<i32> = ordered.iter().map(|dummy| dummy.id).collect();
    let orders: Vec<i64> = ordered.iter().map(|dummy| dummy.order_column).collect();
    let expected_orders: Vec<i64> = (1..=ordered.len() as i64).collect();
    assert_eq!(actual, ids);
    assert_eq!(orders, expected_orders);
    Ok(())
}

/// The ids 1 to 20 with `moves` applied, as `(from, to)` positions counted from 1.
fn ids_after(moves: &[(usize, usize)]) -> Vec<i32> {
    let mut ids: Vec<i32> = (1..=20).collect();
    for &(from, to) in moves {
        let id = ids.remove(from - 1);
        ids.insert(to - 1, id);
    }
    ids
}

#[laravel::test(app = create)]
async fn it_leaves_no_gap_when_moving_to_the_first_place(_app: Application) -> laravel::Result<()> {
    seed().await?;

    find(3).await?.move_to_start().await?;

    assert_order(&ids_after(&[(3, 1)])).await
}

#[laravel::test(app = create)]
async fn it_leaves_no_gap_when_moving_after_a_model(_app: Application) -> laravel::Result<()> {
    seed().await?;

    find(2).await?.move_after(&find(5).await?).await?;
    assert_order(&ids_after(&[(2, 5)])).await?;

    find(2).await?.move_after(&find(1).await?).await?;
    assert_order(&ids_after(&[])).await
}

#[laravel::test(app = create)]
async fn it_leaves_no_gap_when_moving_before_a_model(_app: Application) -> laravel::Result<()> {
    seed().await?;

    find(2).await?.move_before(&find(5).await?).await?;
    assert_order(&ids_after(&[(2, 4)])).await?;

    find(2).await?.move_before(&find(3).await?).await?;
    assert_order(&ids_after(&[])).await
}

#[laravel::test(app = create)]
async fn it_keeps_the_order_when_moving_to_where_a_model_already_is(_app: Application) -> laravel::Result<()> {
    seed().await?;

    find(3).await?.move_after(&find(2).await?).await?;
    find(3).await?.move_before(&find(4).await?).await?;
    find(3).await?.move_after(&find(3).await?).await?;
    find(3).await?.move_before(&find(3).await?).await?;

    assert_order(&ids_after(&[])).await
}

/// Gives row `id` the order number `order`, so that two rows share it.
async fn set_order(id: i32, order: i64) -> laravel::Result<()> {
    Dummy::query()
        .filter(Dummy::id.eq(id))
        .update()
        .order_column(order)
        .await?;
    Ok(())
}

#[laravel::test(app = create)]
async fn it_moves_a_model_that_shares_its_order_number(_app: Application) -> laravel::Result<()> {
    seed().await?;
    set_order(3, 2).await?;

    find(3).await?.move_after(&find(2).await?).await?;
    assert!(find(2).await?.order_column < find(3).await?.order_column);

    set_order(3, 2).await?;
    find(3).await?.move_before(&find(2).await?).await?;
    assert!(find(3).await?.order_column < find(2).await?.order_column);

    set_order(3, 1).await?;
    find(3).await?.move_to_start().await?;
    assert!(find(3).await?.order_column < find(1).await?.order_column);
    Ok(())
}
