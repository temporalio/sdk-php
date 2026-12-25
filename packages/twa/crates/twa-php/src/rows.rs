macro_rules! names {
    ($kind:ident { $($variant:ident $name:literal,)* }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $kind {
            $($variant,)*
        }

        impl $kind {
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)*
                }
            }
        }
    };
}

names!(Relative {
    Scope "self",
    Late "static",
    Parent "parent",
});

names!(Inclusion {
    Eval "eval",
    Include "include",
    IncludeOnce "include_once",
    Require "require",
    RequireOnce "require_once",
});
