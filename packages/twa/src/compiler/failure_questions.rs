use super::Compiler;

impl<'a> Compiler<'a> {
    pub(crate) fn ask_getter(&mut self, name: &str) {
        self.questions.getters.insert(name.into());
    }

    pub(crate) fn ask_class(&mut self, class: &str) {
        self.questions.classes.insert(class.into());
    }

    pub(crate) fn ask_causes(&mut self) {
        self.questions.causes = true;
    }

    pub(crate) fn ask_causes_of_thrown(&mut self) {
        self.questions.causes_of_thrown = true;
    }

    pub(crate) fn ask_thrown_causes(&mut self) {
        self.questions.throws_causes = true;
    }

    pub(crate) fn show_getter(&mut self, name: &str) {
        self.questions.shown.insert(name.into());
    }
}
