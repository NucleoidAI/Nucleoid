use super::Expr;

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub enum Axis {
    Index(Box<Expr>),
    Slice {
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
    },
    SteppedSlice {
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
        step: Option<Box<Expr>>,
    },
}

impl Axis {
    pub fn parts(&self) -> impl Iterator<Item = &Expr> {
        let parts = match self {
            Axis::Index(index) => [Some(index), None, None],
            Axis::Slice { start, end } => [start.as_ref(), end.as_ref(), None],
            Axis::SteppedSlice { start, end, step } => {
                [start.as_ref(), end.as_ref(), step.as_ref()]
            }
        };
        parts.into_iter().flatten().map(AsRef::as_ref)
    }

    pub(crate) fn parts_mut(&mut self) -> impl Iterator<Item = &mut Expr> {
        let parts = match self {
            Axis::Index(index) => [Some(index), None, None],
            Axis::Slice { start, end } => [start.as_mut(), end.as_mut(), None],
            Axis::SteppedSlice { start, end, step } => {
                [start.as_mut(), end.as_mut(), step.as_mut()]
            }
        };
        parts.into_iter().flatten().map(AsMut::as_mut)
    }

    pub(crate) fn single(self, object: Expr) -> Expr {
        let object = Box::new(object);
        match self {
            Axis::Index(index) => Expr::Index { object, index },
            Axis::Slice { start, end } => Expr::Slice { object, start, end },
            Axis::SteppedSlice { start, end, step } => Expr::SteppedSlice {
                object,
                start,
                end,
                step,
            },
        }
    }
}
