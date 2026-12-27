//! Synthesized function construction.

use super::{Function, Param, Stmt, Symbol};
use crate::{Pos, Type};

impl Function {
    /// Selects the call position for a synthesized helper (§426 rule 1).
    #[must_use]
    pub fn with_caller_position(mut self) -> Self {
        self.synthesized_helper = true;
        self.position_source = super::PositionSource::Caller;
        self
    }

    /// Builds a checker helper whose raise fact is derived with the module (compiler.md §119).
    #[must_use]
    pub fn new_synthesized_helper(
        name: String,
        params: Vec<Param>,
        ret: Type,
        body: Vec<Stmt>,
        pos: Pos,
    ) -> Self {
        Self {
            position_source: super::PositionSource::Own,
            symbol: Symbol::from_full_text(name.clone()),
            name,
            synthesized_helper: true,
            exported: false,
            is_generator: false,
            is_async: false,
            params,
            ret,
            body,
            can_raise: false,
            pos,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesized_helpers_default_to_own_positions() {
        let helper = Function::new_synthesized_helper(
            "helper".into(),
            vec![],
            Type::Void,
            vec![],
            Pos::new("helper.ts", 1, 1),
        );
        assert_eq!(helper.position_source, super::super::PositionSource::Own);
        let helper = helper.with_caller_position();
        assert!(helper.synthesized_helper);
        assert_eq!(helper.position_source, super::super::PositionSource::Caller);
    }
}
