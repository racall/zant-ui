//! Legacy accessors for direct generate/generate_with callers only.
//! Compilation never reads or writes this slot.
use super::*;

thread_local! {
    static LAST: std::cell::RefCell<Vec<Diag>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn last_diag() -> Option<Diag> {
    LAST.with(|slot| slot.borrow().first().cloned())
}

pub fn last_diags() -> Vec<Diag> {
    LAST.with(|slot| slot.borrow().clone())
}

/// Validate the module, register state and handlers, then emit a complete
/// Rust module.
pub fn generate(
    source_name: &str,
    module: &ast::Module,
    options: &Options<'_>,
) -> Result<GeneratedFile> {
    generate_with(source_name, module, options, None)
}

/// [`generate`] with one extra hook-installation step, run after [`install`].
/// Tests replace individual hooks through it; the production entry point
/// passes `None`.
pub fn generate_with(
    source_name: &str,
    module: &ast::Module,
    options: &Options<'_>,
    install_extra: Option<fn(&mut Generator<'_>)>,
) -> Result<GeneratedFile> {
    match generate_detailed(source_name, module, options, install_extra) {
        Ok(file) => {
            LAST.with(|slot| slot.borrow_mut().clear());
            Ok(file)
        }
        Err(error) => {
            LAST.with(|slot| *slot.borrow_mut() = error.into_iter().collect());
            Err(crate::codegen::Error::Tsx)
        }
    }
}
