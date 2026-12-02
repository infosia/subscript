//! The binding record of a function under lowering, and the capture of a
//! binding by reference (compiler.md §374 rule 7, §385 rule 7).

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct BindingId(pub(super) usize);

#[derive(Clone)]
pub(super) struct Binding {
    pub(super) source_name: String,
    pub(super) ty: l::ValueType,
    pub(super) mutable: bool,
    pub(super) storage: Option<l::LocalId>,
    pub(super) value: Option<l::Operand>,
    /// The address of the frame slot of a binding that this lambda
    /// captures by reference, or the receiver address (compiler.md §385 rule 7).
    /// A read loads it, and a store writes it
    /// (compiler.md §374 rule 7).
    pub(super) indirect: Option<l::Operand>,
}

/// The value type of the environment field of a capture by reference.
fn reference_type(capture: &hir::Capture) -> l::ValueType {
    l::ValueType::Address(l::AddressType {
        pointee: capture.ty.clone(),
        array_base: None,
    })
}

impl FunctionBuilder<'_, '_> {
    /// Declares the capture parameter of a binding that the lambda
    /// captures by reference: the parameter is the address of the frame
    /// slot or the receiver, and the binding reads and writes through it (compiler.md §374
    /// rule 7).
    pub(super) fn add_reference_capture(
        &mut self,
        capture: hir::Capture,
    ) -> Result<(), LowerError> {
        let pos = self.function.pos.clone();
        if self.function.owned_environment || self.function.is_async || self.function.is_generator {
            return Err(self.error(
                &pos,
                format!(
                    "capture by reference of `{}` in a lambda that leaves its function",
                    capture.name
                ),
            ));
        }
        let value = self.new_value(reference_type(&capture), Some(capture.name.clone()));
        // compiler.md §385 rule 7: the receiver stays an address.
        if capture.name == "this" {
            self.this_value = Some(l::Operand::Value(value));
        }
        let id = BindingId(self.bindings.len());
        self.bindings.push(Binding {
            source_name: capture.name.clone(),
            ty: l::ValueType::Data(capture.ty.clone()),
            mutable: true,
            storage: None,
            value: None,
            indirect: Some(l::Operand::Value(value)),
        });
        let missing_scope = self.error(&pos, "a lambda has no binding scope");
        self.scopes
            .last_mut()
            .ok_or(missing_scope)?
            .insert(capture.name.clone(), id);
        self.parameters.push(l::Parameter {
            storage: None,
            value,
            source_name: capture.name,
            kind: l::ParameterKind::Capture,
            pos,
        });
        Ok(())
    }

    /// The environment operand of a capture by reference: the address of
    /// the frame slot of the binding. A nested lambda passes on the
    /// address that its own environment holds (compiler.md §374 rule 7).
    pub(super) fn reference_capture_operand(
        &mut self,
        binding: BindingId,
        capture: &hir::Capture,
        pos: &Pos,
    ) -> Result<l::Operand, LowerError> {
        if capture.name == "this" {
            return self
                .this_value
                .clone()
                .ok_or_else(|| self.error(pos, "a receiver capture has no address"));
        }
        let entry = self
            .bindings
            .get(binding.0)
            .ok_or_else(|| self.error(pos, format!("binding {} is missing", binding.0)))?;
        if let Some(address) = entry.indirect.clone() {
            return Ok(address);
        }
        let local = entry.storage.ok_or_else(|| {
            self.error(
                pos,
                format!(
                    "a capture by reference of `{}` has no frame slot",
                    capture.name
                ),
            )
        })?;
        self.emit(
            l::InstructionKind::AddressOfLocal(local),
            Vec::new(),
            Some(reference_type(capture)),
            false,
            Vec::new(),
            pos.clone(),
        )?
        .ok_or_else(|| self.error(pos, "the address of a capture has no value"))
    }
}
