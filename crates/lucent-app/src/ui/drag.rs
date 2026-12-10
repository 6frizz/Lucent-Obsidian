//! Drag an app icon sideways to a new slot, as in PinnedRunningApps.tsx: the drag starts after 6 px of mostly
//! horizontal motion, the dragged icon follows the pointer, its neighbours make room one slot over, and the drop
//! writes the new order to `appOrder` (`orderApps` / `moveId` in src/lib/dockApps.ts).

pub const START_PX: f32 = 6.0;

/// A press becomes a drag once it moved this way.
pub fn starts(dx: f32, dy: f32) -> bool {
    dx.abs() > START_PX && dx.abs() > dy.abs() * 1.2
}

/// Where the dragged icon lands: the number of other slots whose centre lies before its centre in reading order.
/// `centers`: resting centres by app index (layout order).
pub fn target(centers: &[f32], from: usize, center: f32, rtl: bool) -> usize {
    centers.iter().enumerate().filter(|&(i, &c)| i != from && if rtl { c > center } else { c < center }).count()
}

/// Offset of app `i` while `from` is dragged over `to`: the ones in between move one `step` toward `from`.
pub fn sibling_offset(i: usize, from: usize, to: usize, step: f32, rtl: bool) -> f32 {
    let shift = if rtl { -step } else { step };
    if from < to && i > from && i <= to {
        -shift
    } else if from > to && i >= to && i < from {
        shift
    } else {
        0.0
    }
}

/// The ids after moving `from` to `to` (indices in `ids`).
pub fn move_id(ids: &[String], from: usize, to: usize) -> Vec<String> {
    let mut next = ids.to_vec();
    if from < next.len() {
        let moved = next.remove(from);
        next.insert(to.min(next.len()), moved);
    }
    next
}

/// `items` sorted by their place in `order`, unknown ones after in their own order; `max` > 0 keeps the first ones.
pub fn order_by<T>(items: Vec<T>, id: impl Fn(&T) -> &str, order: &[String], max: usize) -> Vec<T> {
    let mut ranked: Vec<(usize, T)> = items.into_iter().enumerate().map(|(i, t)| (order.iter().position(|o| o == id(&t)).unwrap_or(order.len() + i), t)).collect();
    ranked.sort_by_key(|(r, _)| *r);
    let mut out: Vec<T> = ranked.into_iter().map(|(_, t)| t).collect();
    if max > 0 {
        out.truncate(max);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_needs_a_sideways_move() {
        assert!(!starts(6.0, 0.0));
        assert!(starts(7.0, 0.0));
        assert!(!starts(7.0, 6.0), "mostly vertical");
    }

    #[test]
    fn dropping_past_two_neighbours_moves_the_icon_two_slots() {
        let centers = [21.0, 65.0, 109.0, 153.0];
        // App 0 dragged to just past app 2's centre.
        let to = target(&centers, 0, 112.0, false);
        assert_eq!(to, 2);
        assert_eq!((0..4).map(|i| sibling_offset(i, 0, to, 44.0, false)).collect::<Vec<_>>(), [0.0, -44.0, -44.0, 0.0]);
        let ids: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
        assert_eq!(move_id(&ids, 0, to), ["b", "c", "a", "d"]);
        // Right to left: centres are mirrored, the count runs from the right.
        let mirrored = [153.0, 109.0, 65.0, 21.0];
        assert_eq!(target(&mirrored, 0, 62.0, true), 2);
        assert_eq!(sibling_offset(1, 0, 2, 44.0, true), 44.0);
    }

    #[test]
    fn saved_order_first_then_the_rest() {
        let order = ["c".to_string(), "a".to_string()];
        let got = order_by(vec!["a", "b", "c", "d"], |s| *s, &order, 0);
        assert_eq!(got, ["c", "a", "b", "d"]);
        assert_eq!(order_by(vec!["a", "b", "c"], |s| *s, &order, 2), ["c", "a"]);
    }
}
