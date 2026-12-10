//! `Sortable`: the PHP package's `Sortable` interface and `SortableTrait`.

use std::future::Future;

use laravel::db::{Builder, IntoExpr, Values, col};
use laravel::model::{__query, Column, Draft, Model, UpdateBuilder};

use crate::config;
use crate::event::EloquentModelSortedEvent;

/// The model a sort query is built for: a create that is about to insert a row, or a saved
/// model. [`Sortable::build_sort_query`] reads the grouping columns from it.
pub enum SortSubject<'a, M> {
    /// A create, before the row exists: PHP's unsaved model in the `creating` event.
    Creating(&'a Draft<M>),
    /// A saved model.
    Model(&'a M),
}

impl<M: Model> SortSubject<'_, M> {
    /// The value of `column`, or `None` when a create doesn't set it.
    #[must_use]
    pub fn get<T: 'static>(&self, column: Column<M, T>) -> Option<&T> {
        match self {
            Self::Creating(draft) => draft.get(column),
            Self::Model(model) => Some(column.get(model)),
        }
    }
}

/// A sortable model: PHP's `Sortable` interface with `SortableTrait`.
///
/// ```ignore
/// use laravel::model::model;
/// use laravel_sortable::Sortable;
///
/// #[model(hooks)]
/// pub struct Post {
///     pub id: i64,
///     pub title: String,
///     pub order_column: i64,
/// }
///
/// impl Sortable for Post {
///     fn order_column() -> Column<Self, i64> {
///         Post::order_column
///     }
/// }
///
/// laravel_sortable::sortable_hooks!(Post);
/// ```
///
/// PHP sets the order on the model's `creating` event; here the model's
/// [`Hooks::creating`](laravel::model::Hooks::creating) calls [`creating`](crate::creating),
/// which [`sortable_hooks!`](crate::sortable_hooks) does for you.
pub trait Sortable: Model {
    /// The order column: PHP's `$sortable['order_column_name']` (`order_column` by default).
    fn order_column() -> Column<Self, i64>;

    /// Whether a create gets the highest order number + 1: `$sortable['sort_when_creating']`,
    /// [`SortableConfig::sort_when_creating`](crate::SortableConfig::sort_when_creating) by
    /// default.
    fn sort_when_creating() -> bool {
        config::current().sort_when_creating
    }

    /// The rows a model is sorted among: `buildSortQuery`. Every row of the table by default;
    /// filter it to sort within a group, such as the posts of one author:
    ///
    /// ```ignore
    /// fn build_sort_query(model: &SortSubject<'_, Self>) -> Builder<Self> {
    ///     let author = model.get(Post::author_id).copied();
    ///     Post::query().filter(Post::author_id.eq(author.unwrap_or_default()))
    /// }
    /// ```
    fn build_sort_query(_model: &SortSubject<'_, Self>) -> Builder<Self> {
        __query::<Self>()
    }

    /// The rows this model is sorted among: `$model->buildSortQuery()`.
    fn sort_query(&self) -> Builder<Self> {
        Self::build_sort_query(&SortSubject::Model(self))
    }

    /// Orders a query by the order column, ascending: the `ordered()` scope.
    ///
    /// ```ignore
    /// let posts = Post::query().scope(Post::ordered).get().await?;
    /// ```
    fn ordered(query: Builder<Self>) -> Builder<Self> {
        query.order_by(Self::order_column().asc())
    }

    /// Orders a query by the order column, descending: `ordered('desc')`.
    fn ordered_desc(query: Builder<Self>) -> Builder<Self> {
        query.order_by(Self::order_column().desc())
    }

    /// The highest order number among this model's [`sort_query`](Self::sort_query), `0` when
    /// there are no rows: `getHighestOrderNumber`.
    fn highest_order_number(&self) -> impl Future<Output = laravel::Result<i64>> + Send {
        let max = self.sort_query().max::<i64>(Self::order_column());
        async move { Ok(max.await?.unwrap_or(0)) }
    }

    /// The lowest order number among this model's [`sort_query`](Self::sort_query), `0` when
    /// there are no rows: `getLowestOrderNumber`.
    fn lowest_order_number(&self) -> impl Future<Output = laravel::Result<i64>> + Send {
        let min = self.sort_query().min::<i64>(Self::order_column());
        async move { Ok(min.await?.unwrap_or(0)) }
    }

    /// Reorders the rows: the row whose key is the first of `ids` gets `start_order`, the second
    /// `start_order + 1`, and so on: `setNewOrder($ids, $startOrder, $primaryKeyColumn)`.
    /// `primary_key_column` names the column `ids` match, the model's key when `None`. Then
    /// dispatches [`EloquentModelSortedEvent`]. With
    /// [`ignore_timestamps`](crate::SortableConfig::ignore_timestamps), `updated_at` is left
    /// alone.
    fn set_new_order<I>(
        ids: I,
        start_order: i64,
        primary_key_column: Option<&str>,
    ) -> impl Future<Output = laravel::Result<()>> + Send
    where
        I: IntoIterator<Item: IntoExpr + Send + 'static>,
    {
        Self::set_new_order_using(ids, start_order, primary_key_column, |query| query)
    }

    /// [`set_new_order`](Self::set_new_order) with a closure that changes each row's update
    /// query: the `$modifyQuery` argument of `setNewOrder`.
    fn set_new_order_using<I>(
        ids: I,
        start_order: i64,
        primary_key_column: Option<&str>,
        modify_query: impl Fn(Builder<Self>) -> Builder<Self> + Send,
    ) -> impl Future<Output = laravel::Result<()>> + Send
    where
        I: IntoIterator<Item: IntoExpr + Send + 'static>,
    {
        let ids: Vec<I::Item> = ids.into_iter().collect();
        let primary_key_column = primary_key_column.map_or_else(
            || format!("{}.{}", Self::META.table, Self::META.key.name()),
            str::to_owned,
        );
        let ignore_timestamps = config::current().ignore_timestamps;
        let order_column = Self::order_column().name();
        async move {
            for (order, id) in (start_order..).zip(ids) {
                let mut values = Values::new().set(order_column, order);
                if ignore_timestamps && let Some(stamp) = Self::META.updated_at {
                    values = values.set(stamp.name, col(stamp.name));
                }
                modify_query(__query::<Self>())
                    .filter(col(primary_key_column.as_str()).eq(id))
                    .update_values(values)
                    .await?;
            }
            laravel::event::dispatch(EloquentModelSortedEvent::new::<Self>()).await
        }
    }

    /// [`set_new_order`](Self::set_new_order) matching `ids` against `primary_key_column`:
    /// `setNewOrderByCustomColumn`.
    fn set_new_order_by_custom_column<I>(
        primary_key_column: &str,
        ids: I,
        start_order: i64,
    ) -> impl Future<Output = laravel::Result<()>> + Send
    where
        I: IntoIterator<Item: IntoExpr + Send + 'static>,
    {
        Self::set_new_order(ids, start_order, Some(primary_key_column))
    }

    /// Moves this model right after `model`: `moveAfter`. Only the rows between the two places
    /// shift, so the order numbers stay contiguous.
    fn move_after(&mut self, model: &Self) -> impl Future<Output = laravel::Result<()>> + Send {
        let column = Self::order_column();
        let target = *column.get(model);
        let same_model = Self::META.key.get(model) == Self::META.key.get(self);
        async move {
            let old_order = *column.get(self);
            if old_order > target {
                let between = column.gt(target) & column.lt(old_order);
                shift::<Self>(self.sort_query().filter(between), 1).await?;
                save_order(self, target + 1).await
            } else if old_order < target {
                let between = column.gt(old_order) & column.le(target);
                shift::<Self>(self.sort_query().filter(between), -1).await?;
                save_order(self, target).await
            } else if same_model {
                Ok(())
            } else {
                // Both rows hold the same number: make room after `model`.
                shift::<Self>(self.sort_query().filter(column.gt(target)), 1).await?;
                save_order(self, target + 1).await
            }
        }
    }

    /// Moves this model to `model`'s place, right before it: `moveBefore`. Only the rows between
    /// the two places shift, so the order numbers stay contiguous.
    fn move_before(&mut self, model: &Self) -> impl Future<Output = laravel::Result<()>> + Send {
        let column = Self::order_column();
        let key = Self::META.key;
        let target = *column.get(model);
        let same_model = key.get(model) == key.get(self);
        async move {
            let old_order = *column.get(self);
            if old_order > target {
                let between = column.ge(target) & column.lt(old_order);
                shift::<Self>(self.sort_query().filter(between), 1).await?;
                save_order(self, target).await
            } else if old_order < target {
                let between = column.gt(old_order) & column.lt(target);
                shift::<Self>(self.sort_query().filter(between), -1).await?;
                save_order(self, target - 1).await
            } else if same_model {
                Ok(())
            } else {
                // Both rows hold the same number: move `model` and the rows after it down.
                let others = column.ge(target) & key.ne(key.get(self).clone());
                shift::<Self>(self.sort_query().filter(others), 1).await?;
                Ok(())
            }
        }
    }

    /// Swaps this model with the next one in order, if there is one: `moveOrderDown`.
    fn move_order_down(&mut self) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let column = Self::order_column();
            let next = self
                .sort_query()
                .scope(Self::ordered)
                .filter(column.gt(*column.get(self)))
                .first()
                .await?;
            match next {
                Some(mut next) => self.swap_order_with_model(&mut next).await,
                None => Ok(()),
            }
        }
    }

    /// Swaps this model with the previous one in order, if there is one: `moveOrderUp`.
    fn move_order_up(&mut self) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let column = Self::order_column();
            let previous = self
                .sort_query()
                .scope(Self::ordered_desc)
                .filter(column.lt(*column.get(self)))
                .first()
                .await?;
            match previous {
                Some(mut previous) => self.swap_order_with_model(&mut previous).await,
                None => Ok(()),
            }
        }
    }

    /// Swaps the order numbers of this model and `other`, saving both: `swapOrderWithModel`.
    fn swap_order_with_model(&mut self, other: &mut Self) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let column = Self::order_column();
            let old_order_of_other = *column.get(other);
            save_order(other, *column.get(self)).await?;
            save_order(self, old_order_of_other).await
        }
    }

    /// Swaps the order numbers of two models: `swapOrder`.
    fn swap_order(model: &mut Self, other: &mut Self) -> impl Future<Output = laravel::Result<()>> + Send {
        model.swap_order_with_model(other)
    }

    /// Moves this model to the first place, shifting the rows before it down: `moveToStart`.
    fn move_to_start(&mut self) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let column = Self::order_column();
            let Some(first) = self.sort_query().scope(Self::ordered).first().await? else {
                return Ok(());
            };
            let key = Self::META.key;
            if key.get(&first) == key.get(self) {
                return Ok(());
            }
            let old_order = *column.get(self);
            save_order(self, *column.get(&first)).await?;
            // `le`, not `lt`: a row that holds the same number as this one moves after it too.
            let others = self
                .sort_query()
                .filter(key.ne(key.get(self).clone()) & column.le(old_order));
            shift::<Self>(others, 1).await?;
            Ok(())
        }
    }

    /// Moves this model to the last place, shifting the rows after it up: `moveToEnd`.
    fn move_to_end(&mut self) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let column = Self::order_column();
            let max_order = self.highest_order_number().await?;
            let old_order = *column.get(self);
            if old_order == max_order {
                return Ok(());
            }
            save_order(self, max_order).await?;
            let key = Self::META.key;
            let others = self
                .sort_query()
                .filter(key.ne(key.get(self).clone()) & column.gt(old_order));
            shift::<Self>(others, -1).await?;
            Ok(())
        }
    }

    /// Whether this model has the highest order number: `isLastInOrder`.
    fn is_last_in_order(&self) -> impl Future<Output = laravel::Result<bool>> + Send {
        async move { Ok(*Self::order_column().get(self) == self.highest_order_number().await?) }
    }

    /// Whether this model has the lowest order number: `isFirstInOrder`.
    fn is_first_in_order(&self) -> impl Future<Output = laravel::Result<bool>> + Send {
        async move { Ok(*Self::order_column().get(self) == self.lowest_order_number().await?) }
    }
}

/// Adds `amount` to the order column of every row `query` matches, as PHP's query `increment`
/// and `decrement`: no hooks or model events, and `updated_at` is touched.
fn shift<M: Sortable>(query: Builder<M>, amount: i64) -> impl Future<Output = laravel::Result<u64>> + Send {
    let name = M::order_column().name();
    query.update_values(Values::new().set(name, col(name) + amount))
}

/// Sets the model's order number and saves it, running its `updating` hook and dispatching
/// `Updated`, as PHP's `$model->save()`.
async fn save_order<M: Sortable>(model: &mut M, order: i64) -> laravel::Result<()> {
    UpdateBuilder::new(model).set(M::order_column(), order).await
}

/// Gives a create the highest order number + 1 when
/// [`sort_when_creating`](Sortable::sort_when_creating) is on: call it from your model's
/// `Hooks::creating`, as PHP's `creating` listener calls `setHighestOrderNumber`.
///
/// # Errors
///
/// Fails when the `max` query fails.
pub async fn creating<M: Sortable>(draft: &mut Draft<M>) -> laravel::Result<()> {
    if !M::sort_when_creating() {
        return Ok(());
    }
    let max = M::build_sort_query(&SortSubject::Creating(&*draft)).max::<i64>(M::order_column());
    let highest = max.await?.unwrap_or(0);
    draft.set(M::order_column(), highest + 1);
    Ok(())
}

/// Implements [`Hooks`](laravel::model::Hooks) for a [`Sortable`] model, calling
/// [`creating`](crate::creating). A model with hooks of its own calls that function from its
/// `creating` hook instead.
#[macro_export]
macro_rules! sortable_hooks {
    ($model:ty) => {
        impl ::laravel::model::Hooks for $model {
            async fn creating(draft: &mut ::laravel::model::Draft<Self>) -> ::laravel::Result<()> {
                $crate::creating(draft).await
            }
        }
    };
}
