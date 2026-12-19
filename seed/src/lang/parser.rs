//! Recursive-descent parser for TamXL v0.

use super::ast::*;
use super::lexer::{Kw, Tok, Token};

type R<T> = Result<T, String>;

pub struct Parser<'a> {
    toks: &'a [Token],
    pos: usize,
    file: String,
    next_id: &'a mut ExprId,
}

/// Parses one file; expression ids continue from `next_id` so several files share one id space.
pub fn parse(tokens: &[Token], file: &str, next_id: &mut ExprId) -> R<Program> {
    let mut p = Parser { toks: tokens, pos: 0, file: file.to_string(), next_id };
    p.parse_program().map_err(|e| format!("{}:{}: {}", file, p.line(), e))
}

impl<'a> Parser<'a> {
    fn peek(&self) -> &Tok {
        &self.toks[self.pos].tok
    }

    fn peek_at(&self, n: usize) -> &Tok {
        &self.toks[(self.pos + n).min(self.toks.len() - 1)].tok
    }

    fn line(&self) -> u32 {
        self.toks[self.pos.min(self.toks.len() - 1)].line
    }

    fn next(&mut self) -> Tok {
        let t = self.toks[self.pos].tok.clone();
        if self.pos < self.toks.len() - 1 {
            self.pos += 1;
        }
        t
    }

    fn id(&mut self) -> ExprId {
        let id = *self.next_id;
        *self.next_id += 1;
        id
    }

    fn mk(&mut self, line: u32, kind: ExprKind) -> Expr {
        Expr { id: self.id(), line, kind }
    }

    fn is_punct(&self, p: &str) -> bool {
        matches!(self.peek(), Tok::Punct(q) if *q == p)
    }

    fn is_kw(&self, k: Kw) -> bool {
        matches!(self.peek(), Tok::Kw(q) if *q == k)
    }

    fn eat_punct(&mut self, p: &str) -> bool {
        if self.is_punct(p) {
            self.next();
            true
        } else {
            false
        }
    }

    fn eat_kw(&mut self, k: Kw) -> bool {
        if self.is_kw(k) {
            self.next();
            true
        } else {
            false
        }
    }

    fn expect_punct(&mut self, p: &str) -> R<()> {
        if self.eat_punct(p) { Ok(()) } else { Err(format!("expected '{}', found {}", p, describe(self.peek()))) }
    }

    fn expect_kw(&mut self, k: Kw) -> R<()> {
        if self.eat_kw(k) { Ok(()) } else { Err(format!("expected '{}', found {}", k.name(), describe(self.peek()))) }
    }

    fn ident(&mut self) -> R<String> {
        match self.peek().clone() {
            Tok::Ident(s) => {
                self.next();
                Ok(s)
            }
            t => Err(format!("expected a name, found {}", describe(&t))),
        }
    }

    fn skip_newlines(&mut self) {
        while matches!(self.peek(), Tok::Newline) {
            self.next();
        }
    }

    fn end_of_statement(&mut self) -> R<()> {
        match self.peek() {
            Tok::Newline => {
                self.next();
                Ok(())
            }
            Tok::Eof | Tok::Kw(Kw::End) | Tok::Kw(Kw::Else) | Tok::Kw(Kw::Elif) | Tok::Kw(Kw::Case) => Ok(()),
            t => Err(format!("unexpected {} after statement", describe(t))),
        }
    }

    fn parse_program(&mut self) -> R<Program> {
        let mut prog = Program::default();
        loop {
            self.skip_newlines();
            let line = self.line();
            match self.peek().clone() {
                Tok::Eof => break,
                Tok::Kw(Kw::Use) => {
                    self.next();
                    match self.next() {
                        Tok::Str(s) => prog.uses.push((String::from_utf8_lossy(&s).to_string(), line)),
                        t => return Err(format!("use needs a file name string, found {}", describe(&t))),
                    }
                    self.end_of_statement()?;
                }
                Tok::Kw(Kw::Type) => {
                    self.next();
                    let name = self.ident()?;
                    self.expect_punct("=")?;
                    let base = self.parse_type()?;
                    self.end_of_statement()?;
                    prog.types.push(TypeDecl { name, base, line, file: self.file.clone() });
                }
                Tok::Kw(Kw::Record) => prog.records.push(self.parse_record()?),
                Tok::Kw(Kw::Union) => prog.unions.push(self.parse_union()?),
                Tok::Kw(Kw::Const) => {
                    self.next();
                    let name = self.ident()?;
                    self.expect_punct(":")?;
                    let ty = self.parse_type()?;
                    self.expect_punct("=")?;
                    let value = self.parse_expr()?;
                    self.end_of_statement()?;
                    prog.consts.push(ConstDecl { name, ty, value, line, file: self.file.clone() });
                }
                Tok::Kw(Kw::Static) => {
                    self.next();
                    let name = self.ident()?;
                    self.expect_punct(":")?;
                    let ty = self.parse_type()?;
                    // After `in` comes core or a domain, which the checker resolves.
                    let mut core = false;
                    let mut domain = None;
                    if self.eat_kw(Kw::In) {
                        let place = self.ident()?;
                        if place == "core" {
                            core = true;
                        } else if Ctx::from_name(&place).is_some() {
                            return Err("only core or a domain may follow the in of a static".to_string());
                        } else {
                            domain = Some(place);
                        }
                    }
                    let plain = !core && domain.is_none();
                    // `shared` and `guarded by` are words only here, so they stay free as names elsewhere.
                    let mut shared = false;
                    let mut guard = None;
                    if plain && matches!(self.peek(), Tok::Ident(w) if w == "shared") {
                        self.next();
                        shared = true;
                    } else if plain && matches!(self.peek(), Tok::Ident(w) if w == "guarded") {
                        self.next();
                        if self.ident()? != "by" {
                            return Err("guarded is followed by: by lock".to_string());
                        }
                        guard = Some(self.ident()?);
                    }
                    let init = if self.eat_punct("=") { Some(self.parse_expr()?) } else { None };
                    self.end_of_statement()?;
                    prog.statics.push(StaticDecl { name, ty, init, line, file: self.file.clone(), arena: None, core, shared, guard, domain });
                }
                // `domain d after a, b`: two names in a row start no other declaration, so the words stay free as names.
                Tok::Ident(w) if w == "domain" && matches!(self.peek_at(1), Tok::Ident(_)) => {
                    self.next();
                    let name = self.ident()?;
                    if Ctx::from_name(&name).is_some() {
                        return Err(format!("'{}' is a built-in context, not a domain", name));
                    }
                    let mut after = Vec::new();
                    if matches!(self.peek(), Tok::Ident(w) if w == "after") {
                        self.next();
                        loop {
                            after.push(self.ident()?);
                            if !self.eat_punct(",") {
                                break;
                            }
                        }
                    }
                    self.end_of_statement()?;
                    let ty = TypeExpr::Name("u64".to_string());
                    let lock = StaticDecl { name: domain_static(&name), ty, init: None, line, file: self.file.clone(), arena: None, core: false, shared: true, guard: None, domain: None };
                    prog.statics.push(lock);
                    prog.domains.push(DomainDecl { name, after, line, file: self.file.clone() });
                }
                Tok::Kw(Kw::Arena) => prog.statics.push(self.parse_arena()?),
                Tok::Kw(Kw::Proc) => prog.procs.push(self.parse_proc(false)?),
                Tok::Kw(Kw::Handler) => prog.procs.push(self.parse_handler()?),
                Tok::Kw(Kw::Asm) => {
                    self.next();
                    prog.procs.push(self.parse_proc(true)?);
                }
                t => return Err(format!("expected a declaration, found {}", describe(&t))),
            }
        }
        Ok(prog)
    }

    /// `arena name : [T; N] in lifetime`; the name may not be a built-in space, the lifetime not a built-in context.
    fn parse_arena(&mut self) -> R<StaticDecl> {
        let line = self.line();
        self.expect_kw(Kw::Arena)?;
        let name = self.ident()?;
        if Space::from_name(&name).is_some() {
            return Err(format!("'{}' is a built-in space, not an arena", name));
        }
        self.expect_punct(":")?;
        if !self.is_punct("[") {
            return Err("an arena is declared as: arena name : [T; N] in lifetime".to_string());
        }
        let ty = self.parse_type()?;
        self.expect_kw(Kw::In)?;
        let life = self.ident()?;
        if Ctx::from_name(&life).is_some() {
            return Err(format!("'{}' is a built-in context, not a lifetime", life));
        }
        self.end_of_statement()?;
        Ok(StaticDecl { name, ty, init: None, line, file: self.file.clone(), arena: Some(life), core: false, shared: false, guard: None, domain: None })
    }

    fn parse_record(&mut self) -> R<RecordDecl> {
        let line = self.line();
        self.expect_kw(Kw::Record)?;
        let name = self.ident()?;
        let mut fields = Vec::new();
        let mut pending_align: Option<Expr> = None;
        loop {
            self.skip_newlines();
            if self.eat_kw(Kw::End) {
                break;
            }
            if self.eat_kw(Kw::Align) {
                pending_align = Some(self.parse_expr()?);
                self.end_of_statement()?;
                continue;
            }
            let fname = self.ident()?;
            self.expect_punct(":")?;
            let ty = self.parse_type()?;
            fields.push(FieldDecl { name: fname, ty, align: pending_align.take() });
            match self.peek() {
                Tok::Ident(_) | Tok::Kw(Kw::End) => {}
                _ => self.end_of_statement()?,
            }
        }
        if pending_align.is_some() {
            return Err("align must be followed by a field".to_string());
        }
        Ok(RecordDecl { name, fields, line, file: self.file.clone() })
    }

    fn parse_union(&mut self) -> R<UnionDecl> {
        let line = self.line();
        self.expect_kw(Kw::Union)?;
        let name = self.ident()?;
        let mut cases = Vec::new();
        loop {
            self.skip_newlines();
            if self.eat_kw(Kw::End) {
                break;
            }
            let cname = self.ident()?;
            let ty = if self.eat_punct(":") { Some(self.parse_type()?) } else { None };
            cases.push((cname, ty));
            match self.peek() {
                Tok::Ident(_) | Tok::Kw(Kw::End) => {}
                _ => self.end_of_statement()?,
            }
        }
        Ok(UnionDecl { name, cases, line, file: self.file.clone() })
    }

    fn parse_proc(&mut self, is_asm: bool) -> R<ProcDecl> {
        let line = self.line();
        self.expect_kw(Kw::Proc)?;
        let name = self.ident()?;
        self.expect_punct("(")?;
        let mut params = Vec::new();
        if !self.is_punct(")") {
            loop {
                let pname = self.ident()?;
                self.expect_punct(":")?;
                let ty = self.parse_type()?;
                params.push(Param { name: pname, ty });
                if !self.eat_punct(",") {
                    break;
                }
            }
        }
        self.expect_punct(")")?;
        let ret = if self.eat_punct("->") { Some(self.parse_type()?) } else { None };
        let ctx = if self.eat_kw(Kw::In) { self.parse_ctx()? } else { CtxExpr::Known(Ctx::Any) };
        let body = if is_asm {
            self.skip_newlines();
            let text = match self.next() {
                Tok::AsmBody(s) => s,
                t => return Err(format!("expected the asm body, found {}", describe(&t))),
            };
            self.expect_kw(Kw::End)?;
            ProcBody::Asm(text)
        } else {
            let stmts = self.parse_block()?;
            self.expect_kw(Kw::End)?;
            ProcBody::Code(stmts)
        };
        self.end_of_statement()?;
        Ok(ProcDecl { name, params, ret, ctx, body, line, file: self.file.clone(), vector: None })
    }

    fn parse_handler(&mut self) -> R<ProcDecl> {
        let line = self.line();
        self.expect_kw(Kw::Handler)?;
        let name = self.ident()?;
        if self.ident()? != "at" {
            return Err("a handler is declared as: handler name at <vector> (f: @IrqFrame)".to_string());
        }
        let vector = self.parse_atom()?;
        self.expect_punct("(")?;
        let mut params = Vec::new();
        if !self.is_punct(")") {
            loop {
                let pname = self.ident()?;
                self.expect_punct(":")?;
                let ty = self.parse_type()?;
                params.push(Param { name: pname, ty });
                if !self.eat_punct(",") {
                    break;
                }
            }
        }
        self.expect_punct(")")?;
        let stmts = self.parse_block()?;
        self.expect_kw(Kw::End)?;
        self.end_of_statement()?;
        Ok(ProcDecl {
            name,
            params,
            ret: None,
            ctx: CtxExpr::Known(Ctx::Irq),
            body: ProcBody::Code(stmts),
            line,
            file: self.file.clone(),
            vector: Some(vector),
        })
    }

    /// A context after `in`: a built-in one, else a name the checker resolves to a lifetime.
    fn parse_ctx(&mut self) -> R<CtxExpr> {
        let name = self.ident()?;
        Ok(match Ctx::from_name(&name) {
            Some(c) => CtxExpr::Known(c),
            None => CtxExpr::Named(name),
        })
    }

    /// Parses statements up to (not including) `end`, `else`, `elif` or `case`.
    fn parse_block(&mut self) -> R<Vec<Stmt>> {
        let mut stmts = Vec::new();
        loop {
            self.skip_newlines();
            match self.peek() {
                Tok::Kw(Kw::End) | Tok::Kw(Kw::Else) | Tok::Kw(Kw::Elif) | Tok::Kw(Kw::Case) => return Ok(stmts),
                Tok::Eof => return Err("unexpected end of file inside a block".to_string()),
                _ => stmts.push(self.parse_stmt()?),
            }
        }
    }

    fn parse_stmt(&mut self) -> R<Stmt> {
        let line = self.line();
        let id = self.id();
        // `name:` names the loop that follows (M105); a statement never started with a name and a colon before.
        let label = if matches!(self.peek(), Tok::Ident(_)) && matches!(self.peek_at(1), Tok::Punct(":")) {
            let name = self.ident()?;
            self.next();
            if !matches!(self.peek(), Tok::Kw(Kw::While | Kw::Loop | Kw::For)) {
                return Err("a label stands before while, loop or for".to_string());
            }
            Some(name)
        } else {
            None
        };
        let kind = match self.peek().clone() {
            Tok::Kw(Kw::Var) => {
                self.next();
                let name = self.ident()?;
                let ty = if self.eat_punct(":") { Some(self.parse_type()?) } else { None };
                let value = if self.eat_punct("=") { Some(self.parse_expr()?) } else { None };
                if ty.is_none() && value.is_none() {
                    return Err("var needs a type or an initial value".to_string());
                }
                self.end_of_statement()?;
                StmtKind::Bind { name, ty, value, mutable: true }
            }
            Tok::Kw(Kw::If) => {
                self.next();
                let mut arms = Vec::new();
                let cond = self.parse_expr()?;
                self.expect_kw(Kw::Then)?;
                let body = self.parse_block()?;
                arms.push((cond, body));
                let mut otherwise = None;
                loop {
                    if self.eat_kw(Kw::Elif) {
                        let c = self.parse_expr()?;
                        self.expect_kw(Kw::Then)?;
                        let b = self.parse_block()?;
                        arms.push((c, b));
                    } else if self.eat_kw(Kw::Else) {
                        otherwise = Some(self.parse_block()?);
                        self.expect_kw(Kw::End)?;
                        break;
                    } else {
                        self.expect_kw(Kw::End)?;
                        break;
                    }
                }
                self.end_of_statement()?;
                StmtKind::If { arms, otherwise }
            }
            Tok::Kw(Kw::While) => {
                self.next();
                let cond = self.parse_expr()?;
                self.expect_kw(Kw::Do)?;
                let body = self.parse_block()?;
                self.expect_kw(Kw::End)?;
                self.end_of_statement()?;
                StmtKind::While { cond, body, label }
            }
            Tok::Kw(Kw::Loop) => {
                self.next();
                let body = self.parse_block()?;
                self.expect_kw(Kw::End)?;
                self.end_of_statement()?;
                StmtKind::Loop { body, label }
            }
            Tok::Kw(Kw::For) => {
                self.next();
                let name = self.ident()?;
                self.expect_kw(Kw::In)?;
                let from = self.parse_expr()?;
                let inclusive = self.eat_punct("..=");
                if !inclusive {
                    self.expect_punct("..")?;
                }
                let to = self.parse_expr()?;
                // `by` and `reverse` are words after the end of the range, where the expression stopped before a name (M106).
                let step = if self.eat_word("by") { Some(self.parse_expr()?) } else { None };
                let reverse = self.eat_word("reverse");
                self.expect_kw(Kw::Do)?;
                let body = self.parse_block()?;
                self.expect_kw(Kw::End)?;
                self.end_of_statement()?;
                StmtKind::For { name, from, to, inclusive, step, reverse, body, label }
            }
            Tok::Kw(Kw::Match) => {
                self.next();
                let subject = self.parse_expr()?;
                self.skip_newlines();
                let mut arms = Vec::new();
                loop {
                    let arm_line = self.line();
                    self.expect_kw(Kw::Case)?;
                    let arm_id = self.id();
                    let mut items = vec![self.case_item()?];
                    while self.eat_punct(",") {
                        items.push(self.case_item()?);
                    }
                    // A single item `Case(name)` binds the payload of a union case.
                    let mut bind = None;
                    if items.iter().any(|i| binding_of(i).is_some()) {
                        if items.len() > 1 {
                            return Err("a binding needs a single case".to_string());
                        }
                        let item = items.pop().expect("item");
                        let ExprKind::Call(callee, mut args) = item.lo.kind else { unreachable!() };
                        let Some(Expr { kind: ExprKind::Name(b), .. }) = args.pop() else { unreachable!() };
                        bind = Some(b);
                        items.push(CaseItem { lo: *callee, hi: None, inclusive: false });
                    }
                    self.expect_kw(Kw::Then)?;
                    let body = self.parse_block()?;
                    arms.push(MatchArm { id: arm_id, items, bind, body, line: arm_line });
                    if !self.is_kw(Kw::Case) {
                        break;
                    }
                }
                let otherwise = if self.eat_kw(Kw::Else) { Some(self.parse_block()?) } else { None };
                self.expect_kw(Kw::End)?;
                self.end_of_statement()?;
                StmtKind::Match { subject, arms, otherwise }
            }
            Tok::Kw(Kw::Break) => {
                self.next();
                let target = self.loop_target()?;
                self.end_of_statement()?;
                StmtKind::Break(target)
            }
            Tok::Kw(Kw::Continue) => {
                self.next();
                let target = self.loop_target()?;
                self.end_of_statement()?;
                StmtKind::Continue(target)
            }
            Tok::Kw(Kw::Return) => {
                self.next();
                let value = if matches!(self.peek(), Tok::Newline | Tok::Eof | Tok::Kw(Kw::End)) {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                self.end_of_statement()?;
                StmtKind::Return(value)
            }
            // `locked m do`: two names in a row start no expression, so the word stays free as a name.
            Tok::Ident(w) if w == "locked" && matches!(self.peek_at(1), Tok::Ident(_)) => {
                self.next();
                let lock = self.ident()?;
                let take = self.lock_call("lock_take", &lock, line);
                let give = self.lock_call("lock_give", &lock, line);
                self.expect_kw(Kw::Do)?;
                let body = self.parse_block()?;
                self.expect_kw(Kw::End)?;
                self.end_of_statement()?;
                StmtKind::Locked { lock, take, give, body, domain: false }
            }
            // `enter d do`: as with locked, two names in a row keep the word free as a name.
            Tok::Ident(w) if w == "enter" && matches!(self.peek_at(1), Tok::Ident(_)) => {
                self.next();
                let lock = domain_static(&self.ident()?);
                let take = self.lock_call("domain_enter", &lock, line);
                let give = self.lock_call("domain_leave", &lock, line);
                self.expect_kw(Kw::Do)?;
                let body = self.parse_block()?;
                self.expect_kw(Kw::End)?;
                self.end_of_statement()?;
                StmtKind::Locked { lock, take, give, body, domain: true }
            }
            Tok::Ident(name) if matches!(self.peek_at(1), Tok::Punct("=")) => {
                self.next();
                self.next();
                let value = self.parse_expr()?;
                self.end_of_statement()?;
                StmtKind::Bind { name, ty: None, value: Some(value), mutable: false }
            }
            _ => {
                let e = self.parse_expr()?;
                if self.eat_punct("<-") {
                    let value = self.parse_expr()?;
                    self.end_of_statement()?;
                    StmtKind::Assign { target: e, value, op: None }
                } else if let Some(op) = compound_op(self.peek()) {
                    self.next();
                    let value = self.parse_expr()?;
                    self.end_of_statement()?;
                    StmtKind::Assign { target: e, value, op: Some(op) }
                } else {
                    self.end_of_statement()?;
                    StmtKind::Expr(e)
                }
            }
        };
        Ok(Stmt { id, line, kind })
    }

    /// One item of a `case`: an expression, and after `..` or `..=` the end of a range (M106).
    fn case_item(&mut self) -> R<CaseItem> {
        let lo = self.parse_expr()?;
        let inclusive = self.eat_punct("..=");
        let hi = if inclusive || self.eat_punct("..") { Some(self.parse_expr()?) } else { None };
        Ok(CaseItem { lo, hi, inclusive })
    }

    /// Consumes the name `word` when it comes next.
    fn eat_word(&mut self, word: &str) -> bool {
        if matches!(self.peek(), Tok::Ident(w) if w == word) {
            self.next();
            true
        } else {
            false
        }
    }

    /// The loop label a `break` or `continue` names, if a name follows it.
    fn loop_target(&mut self) -> R<Option<String>> {
        if matches!(self.peek(), Tok::Ident(_)) { Ok(Some(self.ident()?)) } else { Ok(None) }
    }

    /// `proc_name(&lock)` for a locked statement, with ids in the order the compiler in TamXL takes them: the call, the callee, the &, the name.
    fn lock_call(&mut self, proc_name: &str, lock: &str, line: u32) -> Expr {
        let call_id = self.id();
        let callee = self.mk(line, ExprKind::Name(proc_name.to_string()));
        let name = Expr { id: 0, line, kind: ExprKind::Name(lock.to_string()) };
        let addr_id = self.id();
        let name = Expr { id: self.id(), ..name };
        let addr = Expr { id: addr_id, line, kind: ExprKind::AddrOf(Box::new(name)) };
        Expr { id: call_id, line, kind: ExprKind::Call(Box::new(callee), vec![addr]) }
    }

    pub fn parse_type(&mut self) -> R<TypeExpr> {
        if self.eat_punct("@") {
            return Ok(TypeExpr::Ptr(Space::Mem, Box::new(self.parse_type()?)));
        }
        if self.eat_kw(Kw::Secret) {
            if self.eat_punct("@") {
                let elem = TypeExpr::Secret(Box::new(self.parse_type()?));
                return Ok(TypeExpr::Ptr(Space::Mem, Box::new(elem)));
            }
            return Ok(TypeExpr::Secret(Box::new(self.parse_type()?)));
        }
        if self.eat_punct("[") {
            let elem = self.parse_type()?;
            if !self.eat_punct(";") {
                return Err("array types are written [T; N]".to_string());
            }
            let n = self.parse_expr()?;
            self.expect_punct("]")?;
            return Ok(TypeExpr::Array(Box::new(elem), Box::new(n)));
        }
        if self.eat_kw(Kw::Proc) {
            self.expect_punct("(")?;
            let mut params = Vec::new();
            if !self.is_punct(")") {
                loop {
                    params.push(self.parse_type()?);
                    if !self.eat_punct(",") {
                        break;
                    }
                }
            }
            self.expect_punct(")")?;
            let ret = if self.eat_punct("->") { Some(Box::new(self.parse_type()?)) } else { None };
            let ctx = if self.eat_kw(Kw::In) { self.parse_ctx()? } else { CtxExpr::Known(Ctx::Any) };
            return Ok(TypeExpr::Proc(params, ret, ctx));
        }
        let name = self.ident()?;
        if self.eat_punct("@") {
            let target = Box::new(self.parse_type()?);
            return Ok(match Space::from_name(&name) {
                Some(space) => TypeExpr::Ptr(space, target),
                None => TypeExpr::ArenaPtr(name, target),
            });
        }
        Ok(TypeExpr::Name(name))
    }

    pub fn parse_expr(&mut self) -> R<Expr> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> R<Expr> {
        let mut e = self.parse_and()?;
        while self.is_kw(Kw::Or) {
            let line = self.line();
            self.next();
            let r = self.parse_and()?;
            e = self.mk(line, ExprKind::Binary(BinOp::Or, Box::new(e), Box::new(r)));
        }
        Ok(e)
    }

    fn parse_and(&mut self) -> R<Expr> {
        let mut e = self.parse_cmp()?;
        while self.is_kw(Kw::And) {
            let line = self.line();
            self.next();
            let r = self.parse_cmp()?;
            e = self.mk(line, ExprKind::Binary(BinOp::And, Box::new(e), Box::new(r)));
        }
        Ok(e)
    }

    fn parse_cmp(&mut self) -> R<Expr> {
        let mut e = self.parse_add()?;
        loop {
            let op = match self.peek() {
                Tok::Punct("==") => BinOp::Eq,
                Tok::Punct("!=") => BinOp::Ne,
                Tok::Punct("<") => BinOp::Lt,
                Tok::Punct("<=") => BinOp::Le,
                Tok::Punct(">") => BinOp::Gt,
                Tok::Punct(">=") => BinOp::Ge,
                _ => return Ok(e),
            };
            let line = self.line();
            self.next();
            let r = self.parse_add()?;
            e = self.mk(line, ExprKind::Binary(op, Box::new(e), Box::new(r)));
        }
    }

    fn parse_add(&mut self) -> R<Expr> {
        let mut e = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Tok::Punct("+") => BinOp::Add,
                Tok::Punct("-") => BinOp::Sub,
                Tok::Punct("|") => BinOp::BitOr,
                Tok::Kw(Kw::Xor) => BinOp::BitXor,
                _ => return Ok(e),
            };
            let line = self.line();
            self.next();
            let r = self.parse_mul()?;
            e = self.mk(line, ExprKind::Binary(op, Box::new(e), Box::new(r)));
        }
    }

    fn parse_mul(&mut self) -> R<Expr> {
        let mut e = self.parse_cast()?;
        loop {
            let op = match self.peek() {
                Tok::Punct("*") => BinOp::Mul,
                Tok::Punct("/") => BinOp::Div,
                Tok::Punct("%") => BinOp::Rem,
                Tok::Punct("<<") => BinOp::Shl,
                Tok::Punct(">>") => BinOp::Shr,
                Tok::Punct("&") => BinOp::BitAnd,
                _ => return Ok(e),
            };
            let line = self.line();
            self.next();
            let r = self.parse_cast()?;
            e = self.mk(line, ExprKind::Binary(op, Box::new(e), Box::new(r)));
        }
    }

    fn parse_cast(&mut self) -> R<Expr> {
        let mut e = self.parse_unary()?;
        loop {
            let line = self.line();
            if self.eat_kw(Kw::As) {
                let ty = self.parse_type()?;
                e = self.mk(line, ExprKind::Cast(Box::new(e), ty));
            } else if self.eat_kw(Kw::Is) {
                let case = self.ident()?;
                if self.eat_punct("(") {
                    let bound = self.ident()?;
                    self.expect_punct(")")?;
                    e = self.mk(line, ExprKind::IsBind(Box::new(e), case, bound));
                } else {
                    e = self.mk(line, ExprKind::Is(Box::new(e), case));
                }
            } else {
                return Ok(e);
            }
        }
    }

    fn parse_unary(&mut self) -> R<Expr> {
        let line = self.line();
        if self.eat_punct("-") {
            let e = self.parse_unary()?;
            return Ok(self.mk(line, ExprKind::Unary(UnOp::Neg, Box::new(e))));
        }
        if self.eat_punct("~") {
            let e = self.parse_unary()?;
            return Ok(self.mk(line, ExprKind::Unary(UnOp::BitNot, Box::new(e))));
        }
        if self.eat_kw(Kw::Not) {
            let e = self.parse_unary()?;
            return Ok(self.mk(line, ExprKind::Unary(UnOp::Not, Box::new(e))));
        }
        if self.eat_punct("&") {
            let e = self.parse_unary()?;
            return Ok(self.mk(line, ExprKind::AddrOf(Box::new(e))));
        }
        if self.eat_kw(Kw::Trust) {
            let ty = self.parse_type()?;
            let e = self.parse_unary()?;
            return Ok(self.mk(line, ExprKind::Trust(ty, Box::new(e))));
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> R<Expr> {
        let mut e = self.parse_atom()?;
        loop {
            let line = self.line();
            if self.eat_punct("^") {
                e = self.mk(line, ExprKind::Deref(Box::new(e)));
            } else if self.eat_punct("[") {
                let i = self.parse_expr()?;
                self.expect_punct("]")?;
                e = self.mk(line, ExprKind::Index(Box::new(e), Box::new(i)));
            } else if self.eat_punct(".") {
                let f = self.ident()?;
                e = self.mk(line, ExprKind::Field(Box::new(e), f));
            } else if self.eat_punct("(") {
                let mut args = Vec::new();
                if !self.is_punct(")") {
                    loop {
                        args.push(self.parse_expr()?);
                        if !self.eat_punct(",") {
                            break;
                        }
                    }
                }
                self.expect_punct(")")?;
                e = self.mk(line, ExprKind::Call(Box::new(e), args));
            } else {
                return Ok(e);
            }
        }
    }

    /// `arena.op(name, args...)` after the keyword: a call of the field `op` of the name `arena`, whose first argument is a name.
    fn parse_arena_call(&mut self, line: u32) -> R<Expr> {
        let ns = self.mk(line, ExprKind::Name("arena".to_string()));
        let dot_line = self.line();
        self.expect_punct(".")?;
        let op = self.ident()?;
        let callee = self.mk(dot_line, ExprKind::Field(Box::new(ns), op));
        let call_line = self.line();
        self.expect_punct("(")?;
        let name_line = self.line();
        let target = self.ident()?;
        let mut args = vec![self.mk(name_line, ExprKind::Name(target))];
        while self.eat_punct(",") {
            args.push(self.parse_expr()?);
        }
        self.expect_punct(")")?;
        Ok(self.mk(call_line, ExprKind::Call(Box::new(callee), args)))
    }

    fn parse_atom(&mut self) -> R<Expr> {
        let line = self.line();
        if matches!(self.peek(), Tok::Newline | Tok::Eof | Tok::Kw(Kw::End)) {
            return Err(format!("expected an expression, found {}", describe(self.peek())));
        }
        match self.next() {
            Tok::Int(v) => Ok(self.mk(line, ExprKind::Int(v))),
            Tok::Float(f) => Ok(self.mk(line, ExprKind::Float(f))),
            Tok::Char(c) => Ok(self.mk(line, ExprKind::Int(c as u64))),
            Tok::Str(s) => Ok(self.mk(line, ExprKind::Str(s))),
            Tok::Kw(Kw::True) => Ok(self.mk(line, ExprKind::Bool(true))),
            Tok::Kw(Kw::False) => Ok(self.mk(line, ExprKind::Bool(false))),
            Tok::Ident(name) => Ok(self.mk(line, ExprKind::Name(name))),
            Tok::Kw(Kw::Arena) => self.parse_arena_call(line),
            Tok::Kw(Kw::Sizeof) => {
                self.expect_punct("(")?;
                let ty = self.parse_type()?;
                self.expect_punct(")")?;
                Ok(self.mk(line, ExprKind::Sizeof(ty)))
            }
            Tok::Kw(Kw::Embed) => match self.next() {
                Tok::Str(s) => Ok(self.mk(line, ExprKind::Embed(String::from_utf8_lossy(&s).to_string()))),
                t => Err(format!("embed needs a file name string, found {}", describe(&t))),
            },
            Tok::Punct("(") => {
                let e = self.parse_expr()?;
                self.expect_punct(")")?;
                Ok(e)
            }
            Tok::Punct("[") => {
                let mut items = Vec::new();
                if !self.is_punct("]") {
                    loop {
                        items.push(self.parse_expr()?);
                        if !self.eat_punct(",") {
                            break;
                        }
                    }
                }
                self.expect_punct("]")?;
                Ok(self.mk(line, ExprKind::ArrayLit(items)))
            }
            t => Err(format!("expected an expression, found {}", describe(&t))),
        }
    }
}

/// The operator of a compound assignment token such as `+=` (M105).
/// The bound name of an item of the form `Case(name)`, which binds a union case's payload.
fn binding_of(item: &CaseItem) -> Option<&str> {
    match (&item.lo.kind, &item.hi) {
        (ExprKind::Call(callee, args), None) => match (&callee.kind, args.as_slice()) {
            (ExprKind::Name(_), [Expr { kind: ExprKind::Name(b), .. }]) => Some(b),
            _ => None,
        },
        _ => None,
    }
}

fn compound_op(t: &Tok) -> Option<BinOp> {
    Some(match t {
        Tok::Punct("+=") => BinOp::Add,
        Tok::Punct("-=") => BinOp::Sub,
        Tok::Punct("*=") => BinOp::Mul,
        Tok::Punct("/=") => BinOp::Div,
        Tok::Punct("%=") => BinOp::Rem,
        Tok::Punct("&=") => BinOp::BitAnd,
        Tok::Punct("|=") => BinOp::BitOr,
        Tok::Punct("xor=") => BinOp::BitXor,
        Tok::Punct("<<=") => BinOp::Shl,
        Tok::Punct(">>=") => BinOp::Shr,
        _ => return None,
    })
}

pub fn describe(t: &Tok) -> String {
    match t {
        Tok::Ident(s) => format!("'{}'", s),
        Tok::Int(v) => format!("number {}", v),
        Tok::Float(_) => "a floating-point number".to_string(),
        Tok::Str(_) => "a string".to_string(),
        Tok::Char(c) => format!("character {:?}", *c as char),
        Tok::Kw(k) => format!("'{}'", k.name()),
        Tok::Punct(p) => format!("'{}'", p),
        Tok::AsmBody(_) => "an asm body".to_string(),
        Tok::Newline => "end of line".to_string(),
        Tok::Eof => "end of file".to_string(),
    }
}
