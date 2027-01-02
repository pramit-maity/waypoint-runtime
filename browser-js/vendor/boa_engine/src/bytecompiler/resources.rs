//! Lower declarations to a protected bytecode region in the existing lexical scope.
use super::{ByteCompiler, jump_control::JumpControlInfoFlags};
use boa_ast::{Declaration, StatementListItem, declaration::LexicalDeclaration};

pub(super) fn resource_hint(item: &StatementListItem) -> Option<bool> {
    if let StatementListItem::Declaration(decl) = item {
        match decl.as_ref() {
            Declaration::Lexical(LexicalDeclaration::Using(_)) => return Some(false),
            Declaration::Lexical(LexicalDeclaration::AwaitUsing(_)) => return Some(true),
            _ => {}
        }
    }
    None
}

impl ByteCompiler<'_> {
    pub(super) fn with_resources(
        &mut self,
        asynchronous: bool,
        use_expr: bool,
        body: impl FnOnce(&mut Self),
    ) {
        let stack = self.register_allocator.alloc();
        let failed = self.register_allocator.alloc();
        let jump = self.register_allocator.alloc();
        let error = self.register_allocator.alloc();
        let abrupt = self.register_allocator.alloc();
        self.bytecode.emit_store_undefined(stack.variable());
        self.bytecode.emit_store_false(abrupt.variable());
        self.bytecode.emit_store_true(failed.variable());
        self.bytecode.emit_store_zero(jump.variable());
        self.push_try_with_finally_control_info(&failed, &jump, use_expr);
        let handler = self.push_handler();
        let outer = self.resource_stack.replace(stack.variable());
        body(self);
        self.resource_stack = outer;
        self.bytecode.emit_store_false(failed.variable());
        let normal = self.jump();
        self.patch_handler(handler);
        let catch = self.push_handler();
        self.bytecode.emit_exception(error.variable());
        self.bytecode.emit_store_true(failed.variable());
        let exceptional = self.jump();
        self.patch_handler(catch);
        // A generator .return() carries an empty exception, not an error.
        self.bytecode.emit_store_true(abrupt.variable());
        self.bytecode.emit_store_false(failed.variable());
        self.patch_jump(exceptional);
        self.patch_jump(normal);
        let finally = self.next_opcode_location();
        self.jump_info.last_mut().expect("disposal region").flags |=
            JumpControlInfoFlags::IN_FINALLY;
        let saved = self.register_allocator.alloc();
        let value = self.register_allocator.alloc();
        let done = self.register_allocator.alloc();
        let wait = self.register_allocator.alloc();
        self.bytecode
            .emit_set_register_from_accumulator(saved.variable());
        let start = self.next_opcode_location();
        let cleanup = self.push_handler();
        self.bytecode.emit_resource_pop(
            stack.variable(),
            value.variable(),
            done.variable(),
            wait.variable(),
        );
        let exit = self.jump_if_true(&done);
        if asynchronous {
            let sync = self.jump_if_false(&wait);
            self.bytecode.emit_await(value.variable());
            let resume = self.register_allocator.alloc();
            self.pop_into_register(&resume);
            self.pop_into_register(&value);
            self.generator_next(&value, &resume);
            self.register_allocator.dealloc(resume);
            self.patch_jump(sync);
        }
        self.bytecode.emit_jump(start);
        self.patch_handler(cleanup);
        self.bytecode.emit_exception(value.variable());
        self.bytecode
            .emit_resource_failure(error.variable(), value.variable(), failed.variable());
        self.bytecode.emit_jump(start);
        self.patch_jump(exit);
        self.bytecode.emit_set_accumulator(saved.variable());
        let success = self.jump_if_false(&failed);
        self.bytecode.emit_throw(error.variable());
        self.patch_jump(success);
        let finished = self.jump_if_false(&abrupt);
        self.bytecode.emit_re_throw();
        self.patch_jump(finished);
        self.pop_try_with_finally_control_info(finally);
        for reg in [wait, done, value, saved, abrupt, error, jump, failed, stack] {
            self.register_allocator.dealloc(reg);
        }
    }
}
