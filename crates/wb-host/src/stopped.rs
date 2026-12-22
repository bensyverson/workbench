/// Why a place refuses what it was asked to perform, for `.refused(why: …)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stopped {
    NotOffered,
    Declined,
    TooLarge,
    Limited,
}
