//! Reject generic syntax before codegen or hook expansion can erase it.
//! Parsing retains this syntax for the later monomorphization pass.

use crate::ast::*;
use crate::error::Diag;

type Result = std::result::Result<(), Diag>;

fn error(loc: Loc, msg: &str) -> Result {
    Err(Diag {
        loc,
        msg: msg.to_owned(),
    })
}

pub(crate) fn jsx_type_args(j: &Jsx) -> Result {
    if !j.type_args.is_empty() {
        return error(
            j.loc,
            &format!(
                "`{}` takes no type arguments",
                String::from_utf8_lossy(&j.name)
            ),
        );
    }
    Ok(())
}

pub(crate) fn validate(module: &Module) -> Result {
    let names = module
        .types
        .iter()
        .filter(|decl| !decl.type_params.is_empty())
        .map(|decl| decl.name.name.as_slice())
        .collect();
    Validator { names }.validate_module(module)
}

struct Validator<'a> {
    names: Vec<&'a [u8]>,
}

impl Validator<'_> {
    fn validate_module(&self, module: &Module) -> Result {
        for top in &module.declared {
            if !top.func.type_params.is_empty() {
                return error(top.func.loc, "native functions are not generic");
            }
            self.function(&top.func)?;
        }
        for decl in &module.types {
            self.type_ref(&decl.ty)?;
        }
        for top in &module.functions {
            // a generic plain function is monomorphized (`generic_functions`);
            // generic components and custom hooks are not supported yet
            let plain = super::functions::is_function(&top.func)
                && !crate::hooks::resolve::is_hook_name(&top.func.name);
            if plain {
                self.body(&top.func)?;
            } else {
                self.function(&top.func)?;
            }
        }
        for c in &module.consts {
            self.optional_type(c.ty.as_ref())?;
            self.expr(&c.value)?;
        }
        Ok(())
    }

    fn function(&self, f: &Function) -> Result {
        if !f.type_params.is_empty() {
            let what = if crate::hooks::resolve::is_hook_name(&f.name) {
                "generic custom hooks are not supported yet"
            } else if f.name.first().is_some_and(u8::is_ascii_uppercase) {
                "generic components are not supported yet"
            } else {
                "generic functions are supported as top-level `function` declarations"
            };
            return error(f.loc, what);
        }
        self.body(f)
    }

    /// The parameters, return type and body (the type parameters checked by the
    /// caller).
    fn body(&self, f: &Function) -> Result {
        self.params(&f.params)?;
        self.optional_type(f.ret.as_ref())?;
        match &f.body {
            Body::Block(ss) => self.statements(ss),
            Body::Expr(e) => self.expr(e),
        }
    }

    fn params(&self, ps: &[Param]) -> Result {
        for p in ps {
            self.optional_type(p.ty.as_ref())?;
            self.optional_expr(p.default.as_deref())?;
            for e in &p.destructure_defaults {
                self.optional_expr(e.as_deref())?;
            }
        }
        Ok(())
    }

    fn optional_type(&self, t: Option<&TypeRef>) -> Result {
        t.map_or(Ok(()), |value| self.type_ref(value))
    }

    fn type_ref(&self, t: &TypeRef) -> Result {
        let builtin = matches!(
            t.name.as_slice(),
            b"Record" | b"Map" | b"Set" | b"ReadonlyMap" | b"ReadonlySet" | b"Promise"
        );
        if !t.args.is_empty()
            && !builtin
            && !self.names.contains(&t.name.as_slice())
            && let Some(diag) = super::types::generic_error(t)
        {
            return Err(diag);
        }
        for arg in &t.args {
            self.type_ref(arg)?;
        }
        match t.detail.as_deref() {
            Some(TypeDetail::Array(t)) => self.type_ref(t),
            Some(TypeDetail::Union(ts) | TypeDetail::Intersection(ts) | TypeDetail::Tuple(ts)) => {
                for t in ts {
                    self.type_ref(t)?;
                }
                Ok(())
            }
            Some(TypeDetail::Object(fs)) => {
                for f in fs {
                    self.type_ref(&f.ty)?;
                }
                Ok(())
            }
            Some(TypeDetail::Func(f)) => {
                if !f.type_params.is_empty() {
                    return error(t.loc, "generic functions are not supported yet");
                }
                self.params(&f.params)?;
                self.type_ref(&f.ret)
            }
            _ => Ok(()),
        }
    }

    fn optional_expr(&self, e: Option<&Expr>) -> Result {
        e.map_or(Ok(()), |value| self.expr(value))
    }

    fn jsx(&self, j: &Jsx) -> Result {
        jsx_type_args(j)?;
        for a in &j.attrs {
            self.optional_expr(a.value.as_deref())?;
        }
        for c in &j.children {
            match c {
                Child::Element(j) => self.jsx(j)?,
                Child::Expr(e) => self.optional_expr(e.as_deref())?,
                Child::Text(_) => {}
            }
        }
        Ok(())
    }

    fn expr(&self, e: &Expr) -> Result {
        match &e.data {
            ExprData::Arrow(f) => self.function(f),
            ExprData::Jsx(j) => self.jsx(j),
            ExprData::As(a) => {
                self.type_ref(&a.ty)?;
                self.expr(&a.expr)
            }
            ExprData::Call(c) => {
                self.expr(&c.callee)?;
                for t in &c.type_args {
                    self.type_ref(t)?;
                }
                for a in &c.args {
                    self.expr(a)?;
                }
                Ok(())
            }
            ExprData::Template(t) => {
                for e in &t.exprs {
                    self.expr(e)?;
                }
                Ok(())
            }
            ExprData::Unary(u) => self.expr(&u.operand),
            ExprData::Binary(b) => {
                self.expr(&b.lhs)?;
                self.expr(&b.rhs)
            }
            ExprData::Cond(c) => {
                self.expr(&c.cond)?;
                self.expr(&c.then)?;
                self.expr(&c.else_)
            }
            ExprData::Member(m) => self.expr(&m.object),
            ExprData::Index(i) => {
                self.expr(&i.object)?;
                self.expr(&i.index)
            }
            ExprData::Object(ps) => {
                for p in ps {
                    self.expr(&p.value)?;
                }
                Ok(())
            }
            ExprData::Array(es) => {
                for e in es {
                    self.expr(e)?;
                }
                Ok(())
            }
            ExprData::Spread(e) | ExprData::NonNull(e) => self.expr(e),
            ExprData::Assign(a) => {
                self.expr(&a.target)?;
                self.expr(&a.value)
            }
            ExprData::Update(u) => self.expr(&u.target),
            ExprData::Number(_)
            | ExprData::String(_)
            | ExprData::Boolean(_)
            | ExprData::NullLit
            | ExprData::Ident(_) => Ok(()),
        }
    }

    fn statements(&self, ss: &[Box<Stmt>]) -> Result {
        for s in ss {
            self.stmt(s)?;
        }
        Ok(())
    }

    fn stmt(&self, s: &Stmt) -> Result {
        match &s.data {
            StmtData::Func(f) => self.function(f),
            StmtData::Decl(d) => {
                self.optional_type(d.ty.as_ref())?;
                self.optional_expr(d.init.as_deref())
            }
            StmtData::Ret(e) => self.optional_expr(e.as_deref()),
            StmtData::Expr(e) => self.expr(e),
            StmtData::Block(ss) => self.statements(ss),
            StmtData::Throw(e) => self.expr(e),
            StmtData::Try(t) => {
                self.statements(&t.body)?;
                if let Some(c) = &t.catch {
                    self.statements(&c.body)?;
                }
                t.finally
                    .as_deref()
                    .map_or(Ok(()), |value| self.statements(value))
            }
            StmtData::If(i) => {
                self.expr(&i.cond)?;
                self.stmt(&i.then)?;
                i.else_.as_deref().map_or(Ok(()), |value| self.stmt(value))
            }
            StmtData::For(f) => {
                if let Some(s) = &f.init {
                    self.stmt(s)?;
                }
                self.optional_expr(f.cond.as_deref())?;
                self.optional_expr(f.update.as_deref())?;
                self.stmt(&f.body)
            }
            StmtData::ForOf(f) => {
                self.expr(&f.iterable)?;
                self.stmt(&f.body)
            }
            StmtData::While(w) => {
                self.expr(&w.cond)?;
                self.stmt(&w.body)
            }
            StmtData::Switch(s) => {
                self.expr(&s.value)?;
                for c in &s.cases {
                    self.optional_expr(c.value.as_deref())?;
                    self.statements(&c.body)?;
                }
                Ok(())
            }
            StmtData::Break | StmtData::Continue => Ok(()),
        }
    }
}
