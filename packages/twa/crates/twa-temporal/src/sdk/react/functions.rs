use crate::sdk::method::Method;
use crate::sdk::promise;

pub const ALL: Method = Method { name: "React\\Promise\\all", ..promise::ALL };

pub const ANY: Method = Method { name: "React\\Promise\\any", ..promise::ANY };

pub const RACE: Method = Method { name: "React\\Promise\\race", ..promise::RACE };

pub const REJECT: Method = Method { name: "React\\Promise\\reject", ..promise::REJECT };

pub const RESOLVE: Method = Method { name: "React\\Promise\\resolve", ..promise::RESOLVE };
