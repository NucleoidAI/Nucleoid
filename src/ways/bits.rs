const WIDTH: usize = 128;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Bits(u128);

impl Bits {
    #[must_use]
    pub(super) fn of(members: impl IntoIterator<Item = usize>) -> Self {
        Bits(
            members
                .into_iter()
                .fold(0, |bits, member| bits | (1 << (member % WIDTH))),
        )
    }

    #[must_use]
    pub(super) fn may_include(self, other: Self) -> bool {
        other.0 & !self.0 == 0
    }
}
