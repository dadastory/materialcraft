/// The grid snapping rounds to until `graph.grid.size` sets another, in graph units
pub const GRID_SPACING: u32 = 32;
/// The bounds `graph.grid.size` takes
pub const MIN_GRID_SIZE: u32 = 1;
pub const MAX_GRID_SIZE: u32 = 1024;

/// `position` rounded to the grid of spacing `grid`; `None` does not snap
pub fn snap_position(position: [f32; 2], grid: Option<u32>) -> [f32; 2] {
    position.map(|coordinate| {
        let coordinate = if coordinate.is_finite() { coordinate } else { 0.0 };
        match grid {
            Some(grid) => {
                let grid = f64::from(grid.clamp(MIN_GRID_SIZE, MAX_GRID_SIZE));
                ((f64::from(coordinate) / grid).round() * grid) as f32
            }
            None => coordinate,
        }
    })
}

/// How far a duplicate moves from its source: `base`, or one grid step when snapping to a grid wider than that, so the
/// snap never puts the duplicate back on its source
pub fn duplicate_offset(base: f32, grid: Option<u32>) -> [f32; 2] {
    [grid.map_or(base, |grid| base.max(grid.clamp(MIN_GRID_SIZE, MAX_GRID_SIZE) as f32)); 2]
}

/// Apply the same movement and snapping rule during a drag preview and its commit
pub fn translate(position: [f32; 2], offset: [f32; 2], grid: Option<u32>) -> [f32; 2] {
    snap_position([position[0] + offset[0], position[1] + offset[1]], grid)
}

impl crate::Session {
    /// The grid a move or an add snaps to when `snap` is on: the session's `graph.grid.size`
    pub fn snap_grid(&self, snap: bool) -> Option<u32> {
        snap.then_some(self.grid_size)
    }
}
