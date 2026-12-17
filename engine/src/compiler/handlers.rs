//! Materialize diagnostic arguments in ordinary caller slots. Callback frames
//! enter through the dynamic ABI, so a throw skips the pending write and cleanup.
use super::*;
use execution::DiagnosticEvent as Event;

impl Parser<'_> {
    pub(super) fn handler_builtin(
        &mut self,
        name: &[u8],
        d: usize,
        site: usize,
    ) -> Result<Option<usize>, CompileError> {
        let Some(root) = self.handlers else {
            return Ok(None);
        };
        if name.eq_ignore_ascii_case(b"restore_error_handler") {
            self.expect(K::Lp)?;
            self.expect(K::Rp)?;
            let dst = self.slot()?;
            self.emit_at(I::HandlerRestore { dst }, site, 0)?;
            return Ok(Some(dst));
        }
        let set = name.eq_ignore_ascii_case(b"set_error_handler");
        if !set
            && !name.eq_ignore_ascii_case(b"trigger_error")
            && !name.eq_ignore_ascii_case(b"user_error")
        {
            return Ok(None);
        }
        self.expect(K::Lp)?;
        let names: [Option<&[u8]>; 2] = if set {
            [Some(b"callback"), Some(b"error_levels")]
        } else {
            [Some(b"message"), Some(b"error_level")]
        };
        let [first, level, ..] = self.bind_arguments(&names, 0, None, d)?;
        let src = first.ok_or_else(|| self.error("missing handler argument"))?;
        let level = match level {
            Some(v) => v,
            None => self.constant(Value::Int(if set { 30719 } else { 1024 }))?,
        };
        let dst = if set {
            let dst = self.slot()?;
            self.emit_at(
                I::HandlerSet {
                    dst,
                    root,
                    src,
                    level,
                },
                site,
                2,
            )?;
            dst
        } else {
            self.diagnostic_event(Event::FatalDeprecation, src, Some(level), site)?;
            self.diagnostic_event(Event::User, src, Some(level), site)?
        };
        self.emit(I::Clear { slot: src })?;
        self.emit(I::Clear { slot: level })?;
        Ok(Some(dst))
    }
    pub(super) fn diagnostic_event(
        &mut self,
        event: Event,
        src: usize,
        level: Option<usize>,
        site: usize,
    ) -> Result<usize, CompileError> {
        let base = self.slot()?;
        for _ in 1..8 {
            self.slot()?;
        }
        self.emit_at(
            I::DiagnosticPrepare {
                base,
                src,
                level,
                event,
            },
            site,
            0,
        )?;
        let mut args = Vec::new();
        crate::memory::reserve(&mut args, 4, 4).map_err(|_| self.error("diagnostic arguments"))?;
        args.extend(base + 3..base + 7);
        self.emit_at(
            I::HandlerCall {
                dst: base + 7,
                callable: base + 1,
                args,
            },
            site,
            4,
        )?;
        self.emit_at(I::DiagnosticFinish { base }, site, 0)?;
        Ok(base)
    }
    pub(super) fn handler_update(
        &mut self,
        target: usize,
        old: usize,
        k: K<'_>,
        site: usize,
    ) -> Result<(), CompileError> {
        let event = if k == K::Inc {
            Event::Increment
        } else {
            Event::Decrement
        };
        let src = self.diagnostic_event(event, old, None, site)?;
        self.emit(I::Copy { dst: target, src })?;
        Ok(())
    }
    pub(super) fn handler_read(&mut self, slot: usize, site: usize) -> Result<usize, CompileError> {
        if self.handlers.is_some() && !self.in_method {
            self.diagnostic_event(Event::Read, slot, None, site)
        } else {
            Ok(slot)
        }
    }
}
