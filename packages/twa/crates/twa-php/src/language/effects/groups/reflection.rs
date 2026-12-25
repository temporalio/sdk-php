use super::super::class::{Class::NotKnown, ENVIRONMENT, OUTPUT, PURE, SETTING, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["reflection"],
    functions: Rows {
        other: Some(PURE),
        rows: &[
            (
                SETTING,
                &[
                    "reflectionclass::getdoccomment",
                    "reflectionclassconstant::getdoccomment",
                    "reflectionfunction::isdisabled",
                    "reflectionfunctionabstract::getdoccomment",
                    "reflectionparameter::getdoccomment",
                    "reflectionproperty::getdoccomment",
                ],
            ),
            (
                ENVIRONMENT,
                &[
                    "reflectionclass::__tostring",
                    "reflectionclass::getfilename",
                    "reflectionconstant::__tostring",
                    "reflectionconstant::getfilename",
                    "reflectionextension::*",
                    "reflectionfiber::getexecutingfile",
                    "reflectionfiber::gettrace",
                    "reflectionfunction::__tostring",
                    "reflectionfunctionabstract::__tostring",
                    "reflectionfunctionabstract::getfilename",
                    "reflectiongenerator::getexecutingfile",
                    "reflectiongenerator::gettrace",
                    "reflectionmethod::__tostring",
                    "reflectionreference::getid",
                    "reflectionzendextension::*",
                ],
            ),
            (
                SHARED_STATE,
                &[
                    "reflectionclass::getstaticproperties",
                    "reflectionclass::getstaticpropertyvalue",
                    "reflectionclass::setstaticpropertyvalue",
                    "reflectionfunctionabstract::getstaticvariables",
                ],
            ),
            (OUTPUT, &["reflectionextension::info"]),
            (
                NotKnown("the constructor of the class runs"),
                &["reflectionattribute::newinstance", "reflectionclass::newinstance", "reflectionclass::newinstanceargs"],
            ),
            (
                NotKnown("the reflected function runs"),
                &["reflectionfunction::invoke", "reflectionfunction::invokeargs", "reflectionmethod::invoke", "reflectionmethod::invokeargs"],
            ),
            (NotKnown("a constant expression of the project runs"), &["reflectionattribute::getarguments", "reflectionparameter::getdefaultvalue"]),
            (NotKnown("the property can be static or have a hook"), &["reflectionproperty::getvalue", "reflectionproperty::setvalue"]),
            (NotKnown("the name decides which constant is read"), &["reflectionconstant::getvalue"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[] },
};
