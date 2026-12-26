use std::fmt;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::ast::FunctionDecl;
use crate::environment::Environment;
use crate::interpreter::{Interpreter, Unwind};
use crate::token::Literal;

/// Anything that can appear to the left of `(...)` in a Lox call.
///
/// `Debug` is a supertrait because `Literal` derives `Debug`, and a derived
/// `Debug` needs every payload to be printable. `Display` is what Lox's
/// `print` statement shows the user.
pub trait LoxCallable: fmt::Debug + fmt::Display {
    /// How many arguments the callable expects.
    fn arity(&self) -> usize;

    /// Run it. The interpreter has already checked `arguments.len()`.
    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Literal>,
    ) -> Result<Literal, String>;
}

/// Native function `clock()`: seconds since the Unix epoch.
#[derive(Debug)]
pub struct Clock;

impl LoxCallable for Clock {
    fn arity(&self) -> usize {
        0
    }

    fn call(&self, _: &mut Interpreter, _: Vec<Literal>) -> Result<Literal, String> {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| Literal::Number(elapsed.as_secs_f64()))
            .map_err(|_| "System clock is set before 1970.".to_string())
    }
}

impl fmt::Display for Clock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<native fn>")
    }
}

/// A function written in Lox: its code, plus the scope it was declared in.
pub struct LoxFunction {
    declaration: Rc<FunctionDecl>,
    closure: Environment,
}

impl LoxFunction {
    pub fn new(declaration: Rc<FunctionDecl>, closure: Environment) -> Self {
        LoxFunction {
            declaration,
            closure,
        }
    }
}

impl LoxCallable for LoxFunction {
    fn arity(&self) -> usize {
        self.declaration.params.len()
    }

    /// The one place a `return` is caught.
    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Literal>,
    ) -> Result<Literal, String> {
        // The parent is where the function was declared, not who is calling.
        let scope = Environment::with_enclosing(&self.closure);
        for (param, argument) in self.declaration.params.iter().zip(arguments) {
            scope.define(&param.lexeme, argument);
        }

        match interpreter.execute_block(&self.declaration.body, scope) {
            Ok(()) => Ok(Literal::Nil),
            Err(Unwind::Return { value, .. }) => Ok(value),
            Err(Unwind::Error(message)) => Err(message),
        }
    }
}

/// Not derived: the closure usually contains this very function, so printing
/// it would never end.
impl fmt::Debug for LoxFunction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

impl fmt::Display for LoxFunction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<fn {}>", self.declaration.name.lexeme)
    }
}
