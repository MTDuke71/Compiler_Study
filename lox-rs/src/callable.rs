use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::interpreter::Interpreter;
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
