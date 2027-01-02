//! Shared diagnostic messages and rules. Site examples live in rejection_examples (§311).

pub(crate) const REACTION_RECEIVER_RULE: &str =
    "A reaction callback owns const captures. Copy the needed field into a const.";

pub(crate) const RECEIVER_MESSAGE: &str = "an async arrow cannot capture `this` directly; copy the receiver into a const or use a class field with an async method";
pub(crate) const RECEIVER_RULE: &str = "An async arrow owns const captures. A direct this capture remains outside the accepted surface.";

/// The places where the token `undefined` is legal (§195, §416, §450, §451).
pub(crate) const UNDEFINED_PLACES: &str =
    "`undefined` is legal only as a result `T | undefined`, as a result `void`, in an absence comparison, as an argument at an optional parameter position, as the initializer of a local, field, or module variable with a `T | undefined` type, as an argument of a required `T | undefined` parameter, as an assignment value, conditional operand, or nullish fallback of a `T | undefined` type, as an array literal element with or without spread, as a builtin method argument, as a setter assignment value, as a yield operand with that contextual type, and as a case label of a switch on `string | undefined`";
