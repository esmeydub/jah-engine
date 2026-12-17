//! Reserve request roots only for units using lifecycle hooks. The three
//! tail instructions run after ordinary return, explicit exit or unwinding.
use super::*;
use execution::request::{ARGS, ROOTS};
impl Parser<'_> {
    pub(super) fn plan_request(&mut self) -> Result<(), CompileError> {
        self.destructors = self.class_plans.iter().any(|c| {
            c.methods
                .iter()
                .any(|m| m.name.eq_ignore_ascii_case(b"__destruct"))
        });
        if self.destructors || self.ts.windows(2).any(|p|p[1].k==K::Lp && matches!(p[0].k,K::Name(n) if
       [b"register_shutdown_function".as_slice(),b"set_exception_handler",b"restore_exception_handler"].iter().any(|s|n.eq_ignore_ascii_case(s)))) {
        self.request=Some(self.slots);
        for _ in 0..ROOTS { self.slot()?; }
    }
        Ok(())
    }
    pub(super) fn request_builtin(
        &mut self,
        name: &[u8],
        d: usize,
        site: usize,
    ) -> Result<Option<usize>, CompileError> {
        if name.eq_ignore_ascii_case(b"restore_exception_handler") {
            self.expect(K::Lp)?;
            self.expect(K::Rp)?;
            let dst = self.slot()?;
            self.emit_at(I::ExceptionHandler { dst, src: None }, site, 0)?;
            return Ok(Some(dst));
        }
        if name.eq_ignore_ascii_case(b"set_exception_handler") {
            self.expect(K::Lp)?;
            let args = self.bind_arguments(&[Some(b"callback")], 0, None, d)?;
            let src = args[0].ok_or_else(|| self.error("missing exception handler"))?;
            let dst = self.slot()?;
            self.emit_at(
                I::ExceptionHandler {
                    dst,
                    src: Some(src),
                },
                site,
                1,
            )?;
            self.emit(I::Clear { slot: src })?;
            return Ok(Some(dst));
        }
        if !name.eq_ignore_ascii_case(b"register_shutdown_function") {
            return Ok(None);
        }
        self.expect(K::Lp)?;
        let mut args = Vec::new();
        loop {
            let src = self.expr(0, d + 1)?;
            let dst = self.slot()?;
            self.emit(I::Copy { dst, src })?;
            crate::memory::reserve(&mut args, 1, ARGS + 1)
                .map_err(|_| self.error("shutdown argument limit"))?;
            args.push(dst);
            if self.eat(K::Rp) {
                break;
            }
            self.expect(K::Comma)?;
            if self.eat(K::Rp) {
                break;
            }
        }
        let mut clear = [0; ARGS + 1];
        let n = args.len();
        clear[..n].copy_from_slice(&args);
        self.emit_at(I::ShutdownRegister { args }, site, n)?;
        for &slot in &clear[..n] {
            self.emit(I::Clear { slot })?;
        }
        Ok(Some(self.constant(Value::Null)?))
    }
    pub(super) fn drain(&mut self, shutdown: bool, site: usize) -> Result<(), CompileError> {
        let dst = self.slot()?;
        let mut args = Vec::new();
        crate::memory::reserve(&mut args, 1, 1).map_err(|_| self.error("destructor argument"))?;
        args.push(self.slot()?);
        self.emit_at(
            I::Drain {
                dst,
                args,
                shutdown,
            },
            site,
            0,
        )?;
        Ok(())
    }
    pub(super) fn epilogue(&mut self, site: usize) -> Result<(), CompileError> {
        let Some(base) = self.request else {
            return Ok(());
        };
        let mut args = Vec::new();
        crate::memory::reserve(&mut args, ARGS, ARGS)
            .map_err(|_| self.error("request arguments"))?;
        args.extend(base + 3..base + 3 + ARGS);
        self.emit_at(
            I::RequestCall {
                dst: base + 3 + ARGS,
                callable: base + 2,
                args,
            },
            site,
            0,
        )?;
        self.drain(true, site)?;
        self.emit_at(I::RequestEnd { base }, site, 0)?;
        Ok(())
    }
}
