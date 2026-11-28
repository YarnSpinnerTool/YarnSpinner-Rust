//! # Yarn Spinner for Rust
//! The friendly dialogue creation tool for Rust.
//!
//! This crate provides a runtime for Yarn programs compiled with [`ysc`](https://github.com/YarnSpinnerTool/YarnSpinner-Console).
//! It can be used standalone, but will most likely be used by a crate providing the functionality
//! to a game engine. For example, [Bevy](https://bevyengine.org/) engine support is given by the [`bevy_yarnspinner`](https://crates.io/crates/bevy_yarnspinner) crate.
#![warn(missing_docs, missing_debug_implementations)]

pub use log;

pub mod prelude {
    //! Everything you need to get started using Yarn Spinner.
    pub use crate::core::{
        IntoYarnValueFromNonYarnValue, Language, Library as YarnLibrary, LineId,
        Program as YarnProgram, YarnFn, YarnValue, yarn_library,
    };
    pub use crate::runtime::{
        Command as YarnCommand, CompiledProgramAnalyser as YarnAnalyser,
        Context as YarnAnalysisContext, Dialogue, DialogueError, DialogueEvent, DialogueOption,
        Line as YarnLine, MarkupAttribute, MarkupValue, OptionId, Result as YarnRuntimeResult,
        StringTable, TextProvider, VariableStorage,
    };
}

pub mod core {
    //! Core types and traits that are used by the runtime and by engine integrations.
    pub use yarnspinner_core::prelude::{
        CURRENT_PROJECT_FILE_VERSION, CompiledProject, CsvParseError, DecodeError, FromSlice,
        Header, Instruction, IntoYarnValueFromNonYarnValue, InvalidOpCodeError, Language, Library,
        LineId, MetadataLine, Node, Position, Program, Project, ReadCompiledError,
        SUPPORTED_YSC_VERSION, StringsFile, StringsFileRecord, Type, UntypedYarnFn, YarnFn,
        YarnFnParam, YarnFnParamItem, YarnValue, YarnValueCastError, YarnValueWrapper,
        YarnValueWrapperIter, YscLine, YscLines, YscMetadata, optionality, yarn_fn_type,
        yarn_library,
    };
}

pub mod runtime {
    //! Types and traits used by the runtime, in particular the [`Dialogue`] struct.
    pub use yarnspinner_runtime::Result;
    pub use yarnspinner_runtime::markup::{
        CHARACTER_ATTRIBUTE, CHARACTER_ATTRIBUTE_NAME_PROPERTY, MarkupAttribute, MarkupParseError,
        MarkupValue, TRIM_WHITESPACE_PROPERTY,
    };
    pub use yarnspinner_runtime::prelude::*;
}
