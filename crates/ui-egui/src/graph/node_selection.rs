/// The node the Properties panel shows: the one already shown while it stays selected, otherwise the first selected.
/// Adding nodes to a selection keeps the panel on the node picked first; with nothing selected the last one stays.
pub(crate) fn inspected<T: Copy + PartialEq>(selection: &[T], previous: Option<T>) -> Option<T> {
    previous.filter(|shown| selection.contains(shown)).or_else(|| selection.first().copied()).or(previous)
}

#[cfg(test)]
mod tests {
    use super::inspected;

    #[test]
    fn the_first_selected_node_stays_inspected() {
        // Adding to a selection keeps the node picked first
        assert_eq!(inspected(&[1, 2], Some(1)), Some(1));
        // Picking another node alone moves the panel to it
        assert_eq!(inspected(&[2], Some(1)), Some(2));
        // A sweep that does not hold the shown node shows its first node
        assert_eq!(inspected(&[3, 4], Some(1)), Some(3));
        // Clearing the selection keeps the last node shown
        assert_eq!(inspected(&[], Some(1)), Some(1));
    }
}
