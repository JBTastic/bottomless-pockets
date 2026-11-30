//! Where the sidebar goes and how many columns fit (spec/layout.json).

/// Sidebar side of the container screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub const VALUES: [Side; 2] = [Side::Left, Side::Right];

    /// The Java constant name, e.g. `RIGHT`.
    pub fn name(self) -> &'static str {
        match self {
            Side::Left => "LEFT",
            Side::Right => "RIGHT",
        }
    }

    /// Like Java's `valueOf`: the exact constant name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::VALUES.into_iter().find(|v| v.name() == name)
    }
}

/// Computed sidebar placement in GUI pixels; `columns == 0` means hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SidebarLayout {
    pub columns: i32,
    pub x: i32,
    pub width: i32,
}

impl SidebarLayout {
    pub const MARGIN: i32 = 4;
    pub const EDGE: i32 = 2;
    pub const CELL: i32 = 18;
    pub const FRAME: i32 = 7;
    pub const SCROLLBAR: i32 = 8;
    pub const MIN_COLUMNS: i32 = 2;
    pub const MAX_COLUMNS: i32 = 9;
    pub const HIDDEN: SidebarLayout = SidebarLayout {
        columns: 0,
        x: 0,
        width: 0,
    };

    /// Total width for a number of columns.
    pub fn width_for(columns: i32) -> i32 {
        // Java int arithmetic (wraps on overflow)
        Self::FRAME
            .wrapping_add(Self::CELL.wrapping_mul(columns))
            .wrapping_add(Self::SCROLLBAR)
            .wrapping_add(Self::FRAME)
    }

    pub fn compute(
        screen_width: i32,
        container_left: i32,
        container_right: i32,
        side: Side,
    ) -> Self {
        let free = match side {
            Side::Right => screen_width
                .wrapping_sub(container_right)
                .wrapping_sub(Self::MARGIN)
                .wrapping_sub(Self::EDGE),
            Side::Left => container_left
                .wrapping_sub(Self::MARGIN)
                .wrapping_sub(Self::EDGE),
        };
        let columns =
            Self::MAX_COLUMNS.min(free.wrapping_sub(Self::width_for(0)).div_euclid(Self::CELL));
        if columns < Self::MIN_COLUMNS {
            return Self::HIDDEN;
        }
        let w = Self::width_for(columns);
        let x = match side {
            Side::Right => container_right.wrapping_add(Self::MARGIN),
            Side::Left => container_left.wrapping_sub(Self::MARGIN).wrapping_sub(w),
        };
        Self {
            columns,
            x,
            width: w,
        }
    }

    pub fn hidden(&self) -> bool {
        self.columns == 0
    }
}
