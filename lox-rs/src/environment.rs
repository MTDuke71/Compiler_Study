use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::token::Literal;

/// A handle to a scope. Cloning it shares the scope, it does not copy it.
#[derive(Debug, Clone)]
pub struct Environment(Rc<Scope>);

#[derive(Debug)]
struct Scope {
    /// `RefCell`, because every handle to this scope may change its variables.
    values: RefCell<HashMap<String, Literal>>,
    /// Fixed when the scope is created, so it needs no `RefCell`.
    enclosing: Option<Environment>,
}

impl Environment {
    pub fn new() -> Self {
        Self::with_parent(None)
    }

    /// A new, empty scope inside `enclosing`.
    pub fn with_enclosing(enclosing: &Environment) -> Self {
        Self::with_parent(Some(enclosing.clone()))
    }

    fn with_parent(enclosing: Option<Environment>) -> Self {
        Environment(Rc::new(Scope {
            values: RefCell::new(HashMap::new()),
            enclosing,
        }))
    }

    pub fn define(&self, name: &str, value: Literal) {
        self.0.values.borrow_mut().insert(name.to_string(), value);
    }

    /// Read a variable of this scope. Enclosing scopes are not searched: the
    /// resolver has already worked out which scope to ask.
    pub fn get(&self, name: &str) -> Result<Literal, String> {
        match self.0.values.borrow().get(name) {
            Some(value) => Ok(value.clone()),
            None => Err(format!("Undefined variable '{name}'.")),
        }
    }

    /// Change a variable of this scope. It must already exist.
    pub fn assign(&self, name: &str, value: Literal) -> Result<(), String> {
        match self.0.values.borrow_mut().get_mut(name) {
            Some(slot) => {
                *slot = value;
                Ok(())
            }
            None => Err(format!("Undefined variable '{name}'.")),
        }
    }

    /// The scope `depth` steps outward. 0 is this one.
    pub fn ancestor(&self, depth: usize) -> &Environment {
        let mut scope = self;
        for _ in 0..depth {
            scope = scope
                .0
                .enclosing
                .as_ref()
                .expect("the resolver counted more scopes than there are");
        }
        scope
    }
}
