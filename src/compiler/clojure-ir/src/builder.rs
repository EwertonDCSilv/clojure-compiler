//! Deterministic construction helpers for valid-by-construction identifiers.

use crate::{
    Arity, Block, BlockId, BlockParam, Effects, Function, FunctionAbi, Instruction,
    InstructionKind, Region, RegionId, Representation, Terminator, ValueId,
};
use clojure_span::Span;
use std::collections::{BTreeMap, BTreeSet};

/// Incremental builder for one function CFG.
pub struct FunctionBuilder {
    name: String,
    entry: BlockId,
    blocks: Vec<Block>,
    current: BlockId,
    next_block: u32,
    next_value: u32,
    representations: BTreeMap<ValueId, Representation>,
    span: Option<Span>,
    abi: FunctionAbi,
    captures: u32,
    regions: Vec<Region>,
}

impl FunctionBuilder {
    /// Creates a function with an empty entry block ending in `unreachable`.
    pub fn new(name: impl Into<String>) -> Self {
        let entry = BlockId(0);
        Self {
            name: name.into(),
            entry,
            blocks: vec![Block {
                id: entry,
                parameters: Vec::new(),
                instructions: Vec::new(),
                terminator: Terminator::Unreachable,
                region: None,
            }],
            current: entry,
            next_block: 1,
            next_value: 0,
            representations: BTreeMap::new(),
            span: None,
            abi: FunctionAbi::Tagged,
            captures: 0,
            regions: Vec::new(),
        }
    }

    /// Records `span`, the source form of the function, for [`Function::span`].
    pub fn set_span(&mut self, span: Option<Span>) {
        self.span = span;
    }

    /// Sets the calling convention; a new function is [`FunctionAbi::Tagged`].
    pub fn set_abi(&mut self, abi: FunctionAbi) {
        self.abi = abi;
    }

    /// Sets how many values a closure of the function captures.
    pub fn set_captures(&mut self, captures: u32) {
        self.captures = captures;
    }

    /// Appends a parameter of `representation` to the entry block: `self` of a
    /// generic entry, or a parameter of a private entry.
    pub fn add_entry_parameter(&mut self, representation: Representation) -> ValueId {
        let value = self.allocate_value(representation);
        let entry = self.entry;
        // INVARIANT: `new` creates the entry block and no method removes a block.
        self.blocks
            .iter_mut()
            .find(|block| block.id == entry)
            .expect("entry block exists")
            .parameters
            .push(BlockParam {
                value,
                representation,
            });
        value
    }

    /// Creates the entry block of a method of `arity`: one tagged parameter per
    /// positional parameter, then one for the rest sequence.
    pub fn create_method_block(&mut self, arity: Arity) -> BlockId {
        self.create_block(&vec![
            Representation::UnknownTagged;
            arity.parameter_count()
        ])
    }

    /// Declares a `try` region and returns its identifier; declare an outer
    /// region before the regions nested in it.
    pub fn add_region(&mut self, region: Region) -> RegionId {
        self.regions.push(region);
        RegionId(self.regions.len() as u32 - 1)
    }

    /// Places `block` in the innermost `region`, or outside every region.
    ///
    /// # Panics
    ///
    /// Panics when `block` was not created by this builder.
    pub fn set_block_region(&mut self, block: BlockId, region: Option<RegionId>) {
        self.blocks
            .iter_mut()
            .find(|candidate| candidate.id == block)
            .expect("unknown block")
            .region = region;
    }

    /// The parameter values of `block`, in order.
    ///
    /// # Panics
    ///
    /// Panics when `block` was not created by this builder.
    pub fn parameters(&self, block: BlockId) -> Vec<ValueId> {
        self.blocks
            .iter()
            .find(|candidate| candidate.id == block)
            .expect("unknown block")
            .parameters
            .iter()
            .map(|parameter| parameter.value)
            .collect()
    }

    /// Returns the entry block.
    pub fn entry(&self) -> BlockId {
        self.entry
    }

    /// Allocates a new block with the requested parameter representations.
    pub fn create_block(&mut self, parameters: &[Representation]) -> BlockId {
        let id = BlockId(self.next_block);
        self.next_block += 1;
        let parameters = parameters
            .iter()
            .map(|representation| {
                let value = self.allocate_value(*representation);
                BlockParam {
                    value,
                    representation: *representation,
                }
            })
            .collect();
        self.blocks.push(Block {
            id,
            parameters,
            instructions: Vec::new(),
            terminator: Terminator::Unreachable,
            region: None,
        });
        id
    }

    /// Selects the block that receives subsequent instructions.
    pub fn switch_to_block(&mut self, block: BlockId) {
        assert!(
            self.blocks.iter().any(|candidate| candidate.id == block),
            "unknown block"
        );
        self.current = block;
    }

    /// Appends a value-producing instruction.
    pub fn append(
        &mut self,
        kind: InstructionKind,
        representation: Representation,
        effects: Effects,
        span: Option<Span>,
    ) -> ValueId {
        let result = self.allocate_value(representation);
        self.current_block_mut().instructions.push(Instruction {
            result: Some(result),
            kind,
            representation: Some(representation),
            effects,
            span,
        });
        result
    }

    /// Appends a result-less effectful instruction.
    pub fn append_effect(&mut self, kind: InstructionKind, effects: Effects, span: Option<Span>) {
        self.current_block_mut().instructions.push(Instruction {
            result: None,
            kind,
            representation: None,
            effects,
            span,
        });
    }

    /// Replaces the current block terminator.
    pub fn terminate(&mut self, terminator: Terminator) {
        self.current_block_mut().terminator = terminator;
    }

    /// Completes construction.
    pub fn finish(self) -> Function {
        Function {
            name: self.name,
            entry: self.entry,
            blocks: self.blocks,
            representations: self.representations,
            root_slots: BTreeMap::new(),
            argv_callees: BTreeSet::new(),
            private_callees: BTreeSet::new(),
            releases_argv: false,
            own_id: None,
            span: self.span,
            abi: self.abi,
            captures: self.captures,
            regions: self.regions,
        }
    }

    /// Allocates the next value id with `representation`.
    fn allocate_value(&mut self, representation: Representation) -> ValueId {
        let value = ValueId(self.next_value);
        self.next_value += 1;
        self.representations.insert(value, representation);
        value
    }

    /// The block being filled.
    ///
    /// # Panics
    ///
    /// Panics if the current block no longer exists.
    fn current_block_mut(&mut self) -> &mut Block {
        self.blocks
            .iter_mut()
            .find(|block| block.id == self.current)
            .expect("current block exists")
    }
}
