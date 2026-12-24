mod activity;
mod child;
mod continue_as_new;
mod deferred;
mod external;
mod logger;
mod nexus;
mod nexus_handle;
mod promise;
mod throwable;

use crate::api::Call;
use crate::ast::Expr;
use crate::compiler::{Compiler, unsupported};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Environment, Kind, Type, Types};
use std::rc::Rc;

pub struct Receiver<'a> {
    pub owner: &'a Expr,
    pub holder: &'a Type,
}

type ResultOf = fn(&Types, &Call, &Receiver, &Rc<Environment>) -> Result<Type>;
type Translate = fn(&mut Compiler, &Call, &Receiver, &Type, &Rc<Frame>) -> Result<String>;

fn unit(holder: &Type) -> Option<(ResultOf, Translate)> {
    Some(match holder.kind {
        Kind::Activity => (activity::result, activity::translate),
        Kind::Child => (child::result, child::translate),
        Kind::External => (external::result, external::translate),
        Kind::Nexus => (nexus::result, nexus::translate),
        Kind::NexusHandle => (nexus_handle::result, nexus_handle::translate),
        Kind::ContinueAsNew => (continue_as_new::result, continue_as_new::translate),
        Kind::Promise | Kind::Scope => (promise::result, promise::translate),
        Kind::Deferred => (deferred::result, deferred::translate),
        Kind::Logger => (logger::result, logger::translate),
        Kind::Throwable => (throwable::result, throwable::translate),
        _ => return None,
    })
}

pub fn result(holder: &Type) -> Option<ResultOf> {
    unit(holder).map(|(result, _)| result)
}

pub fn translation(holder: &Type) -> Option<Translate> {
    unit(holder).map(|(_, translate)| translate)
}

fn unsupported_method<T>(call: &Call, receiver: &Receiver) -> Result<T> {
    unsupported(call.at, format_args!("method {}() of the type {}", call.name, receiver.holder.kind))
}
