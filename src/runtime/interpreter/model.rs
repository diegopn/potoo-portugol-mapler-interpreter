use std::borrow::Cow;

use crate::ast::{Type, VariableDeclaration};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Value {
    Integer(i64),
    Real(f64),
    Logical(bool),
    Chain(String),
    Character(char),
}

impl Value {
    pub(super) fn data_type(&self) -> Type {
        match self {
            Self::Integer(_) => Type::Integer,
            Self::Real(_) => Type::Real,
            Self::Logical(_) => Type::Logical,
            Self::Chain(_) => Type::Chain,
            Self::Character(_) => Type::Character,
        }
    }

    pub(super) fn display(&self) -> Cow<'_, str> {
        match self {
            Self::Integer(value) => Cow::Owned(value.to_string()),
            Self::Real(value) => Cow::Owned(value.to_string()),
            Self::Logical(true) => Cow::Borrowed("verdadeiro"),
            Self::Logical(false) => Cow::Borrowed("falso"),
            Self::Chain(value) => Cow::Borrowed(value),
            Self::Character(value) => Cow::Owned(value.to_string()),
        }
    }
}

pub(super) struct VariableState {
    pub(super) declaration: VariableDeclaration,
    pub(super) values: Vec<Option<Value>>,
}

pub(super) enum Flow {
    Normal,
    Stop,
}
