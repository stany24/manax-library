//! The bounds of the numeric fields of the owner's limits and the server settings: one table per DTO, read by
//! `validate`, by the server's messages and by the client's forms.

use std::fmt;
use std::ops::RangeInclusive;

/// What a field's value must satisfy.
pub enum Bound<T: 'static> {
    /// Between two fixed numbers.
    Range(RangeInclusive<u32>),
    /// From 1 to the value of another field of the same DTO, named `name`.
    AtMost { name: &'static str, get: fn(&T) -> u32 },
    /// No less than the value of another field of the same DTO, named `name`.
    AtLeast { name: &'static str, get: fn(&T) -> u32 },
}

/// One numeric field of `T`: its name (as in the messages), how to read and write it, and its bound.
pub struct Field<T: 'static> {
    pub name: &'static str,
    pub get: fn(&T) -> u32,
    pub set: fn(&mut T, u32),
    pub bound: Bound<T>,
}

impl<T> Field<T> {
    /// The values this field accepts, given the other fields of `of`.
    pub fn range(&self, of: &T) -> RangeInclusive<u32> {
        match &self.bound {
            Bound::Range(range) => range.clone(),
            Bound::AtMost { get, .. } => 1..=get(of),
            Bound::AtLeast { get, .. } => get(of)..=u32::MAX,
        }
    }

    /// The error of `of` if its value of this field is out of bounds.
    pub fn check(&self, of: &T) -> Result<(), BoundError> {
        if self.range(of).contains(&(self.get)(of)) {
            return Ok(());
        }
        let name = self.name;
        let message = match &self.bound {
            Bound::Range(range) => format!("{name} must be between {} and {}.", range.start(), range.end()),
            Bound::AtMost { name: other, .. } => format!("{name} must be between 1 and {other}."),
            Bound::AtLeast { name: other, .. } => format!("{name} cannot be less than {other}."),
        };
        Err(BoundError { field: name, message })
    }
}

/// A field out of its bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundError {
    /// The name of the field, as in the table.
    pub field: &'static str,
    pub message: String,
}

impl fmt::Display for BoundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for BoundError {}

/// A DTO whose numeric fields have a table of bounds.
pub trait Bounded: Sized + 'static {
    /// In the order they are checked.
    const FIELDS: &'static [Field<Self>];

    /// The first field out of its bound.
    fn validate(&self) -> Result<(), BoundError> {
        Self::FIELDS.iter().try_for_each(|field| field.check(self))
    }

    /// The table row of the field named `name`.
    fn field(name: &str) -> Option<&'static Field<Self>> {
        Self::FIELDS.iter().find(|field| field.name == name)
    }
}

/// A row of a table: `field!(Dto, "Name", name_field, range 1..=9)`, `at_most other "Other"` or `at_least other "Other"`.
macro_rules! field {
    ($dto:ty, $name:literal, $field:ident, range $range:expr) => {
        $crate::dto::bounds::Field {
            name: $name,
            get: |dto: &$dto| dto.$field,
            set: |dto: &mut $dto, value| dto.$field = value,
            bound: $crate::dto::bounds::Bound::Range($range),
        }
    };
    ($dto:ty, $name:literal, $field:ident, at_most $other:ident $other_name:literal) => {
        $crate::dto::bounds::Field {
            name: $name,
            get: |dto: &$dto| dto.$field,
            set: |dto: &mut $dto, value| dto.$field = value,
            bound: $crate::dto::bounds::Bound::AtMost {
                name: $other_name,
                get: |dto: &$dto| dto.$other,
            },
        }
    };
    ($dto:ty, $name:literal, $field:ident, at_least $other:ident $other_name:literal) => {
        $crate::dto::bounds::Field {
            name: $name,
            get: |dto: &$dto| dto.$field,
            set: |dto: &mut $dto, value| dto.$field = value,
            bound: $crate::dto::bounds::Bound::AtLeast {
                name: $other_name,
                get: |dto: &$dto| dto.$other,
            },
        }
    };
}
pub(crate) use field;

/// Checks a table: every default inside its bound, every value just outside refused with its own field's name.
#[cfg(test)]
pub(crate) fn check_table<T: Bounded + Default + fmt::Debug>() {
    let defaults = T::default();
    assert_eq!(defaults.validate(), Ok(()));
    for field in T::FIELDS {
        let value = (field.get)(&defaults);
        assert!(
            field.range(&defaults).contains(&value),
            "{} default {value}",
            field.name
        );
        let range = field.range(&defaults);
        for (outside, accepted) in [
            (range.start().checked_sub(1), false),
            (range.end().checked_add(1), false),
            (Some(*range.start()), true),
            (Some(*range.end()), true),
        ] {
            let Some(outside) = outside else { continue };
            let mut dto = T::default();
            (field.set)(&mut dto, outside);
            // An edge may still break another field that depends on this one.
            match dto.validate() {
                Ok(()) => assert!(accepted, "{} accepts {outside}", field.name),
                Err(error) => assert_eq!(error.field == field.name, !accepted, "{} {outside}", field.name),
            }
        }
    }
}
