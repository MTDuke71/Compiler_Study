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

    pub fn get(&self, name: &str) -> Result<Literal, String> {
        if let Some(value) = self.0.values.borrow().get(name) {
            return Ok(value.clone());
        }
        match &self.0.enclosing {
            Some(enclosing) => enclosing.get(name),
            None => Err(format!("Undefined variable '{name}'.")),
        }
    }

    pub fn assign(&self, name: &str, value: Literal) -> Result<(), String> {
        if let Some(slot) = self.0.values.borrow_mut().get_mut(name) {
            *slot = value;
            return Ok(());
        }
        match &self.0.enclosing {
            Some(enclosing) => enclosing.assign(name, value),
            None => Err(format!("Undefined variable '{name}'.")),
        }
    }
}
