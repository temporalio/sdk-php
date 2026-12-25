#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Statement,
    Block,
    Value,
    Fixed,
}

#[derive(Clone, Debug)]
pub enum Part {
    Text(String),
    Tree(Tree),
}

#[derive(Clone, Debug)]
pub struct Tree {
    pub kind: Kind,
    pub parts: Vec<Part>,
}

pub const HOLE: char = '\u{1}';

impl Tree {
    pub fn new(kind: Kind, form: &str, trees: impl IntoIterator<Item = Tree>) -> Self {
        let mut trees = trees.into_iter();
        let mut parts = vec![];
        for (position, text) in form.split(HOLE).enumerate() {
            if position > 0 {
                parts.push(Part::Tree(trees.next().expect("a tree for each hole")));
            }
            parts.push(Part::Text(text.into()));
        }

        Self { kind, parts }
    }

    pub fn list(trees: Vec<Tree>) -> Self {
        Self { kind: Kind::Fixed, parts: trees.into_iter().map(Part::Tree).collect() }
    }

    pub fn write(&self, text: &mut String) {
        for part in &self.parts {
            match part {
                Part::Text(own) => text.push_str(own),
                Part::Tree(tree) => tree.write(text),
            }
        }
    }

    pub fn count(&self) -> usize {
        1 + self.children().map(Tree::count).sum::<usize>()
    }

    pub fn children(&self) -> impl Iterator<Item = &Tree> {
        self.parts.iter().filter_map(|part| if let Part::Tree(tree) = part { Some(tree) } else { None })
    }

    pub fn at(&self, position: usize) -> &Tree {
        let mut left = position;
        if left == 0 {
            return self;
        }
        left -= 1;
        for child in self.children() {
            let count = child.count();
            if left < count {
                return child.at(left);
            }
            left -= count;
        }

        panic!("a tree has fewer parts")
    }

    pub fn with(&self, position: usize, new: Option<&Tree>) -> Tree {
        if position == 0 {
            return new.cloned().unwrap_or(Tree { kind: self.kind, parts: vec![] });
        }
        let mut left = position - 1;
        let mut parts = vec![];
        for part in &self.parts {
            let Part::Tree(child) = part else {
                parts.push(part.clone());
                continue;
            };
            let count = child.count();
            if left < count {
                parts.push(Part::Tree(child.with(left, new)));
                left = usize::MAX;
            } else {
                parts.push(part.clone());
                left = left.saturating_sub(if left == usize::MAX { 0 } else { count });
            }
        }

        Tree { kind: self.kind, parts }
    }
}
