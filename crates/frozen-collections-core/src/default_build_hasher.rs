//! The default hash builder.

#[cfg(test)]
use foldhash::fast::FixedState;
#[cfg(not(test))]
use foldhash::fast::RandomState;

/// The default hash builder used by the frozen collections.
#[cfg(test)]
pub type DefaultBuildHasher = FixedState;

/// The default hash builder used by the frozen collections.
#[cfg(not(test))]
pub type DefaultBuildHasher = RandomState;
