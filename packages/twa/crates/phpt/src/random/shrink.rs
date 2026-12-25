use super::tree::{Kind, Tree};

pub fn shrink(mut tree: Tree, is_wrong: &dyn Fn(&Tree) -> bool) -> Tree {
    loop {
        let before = tree.count();
        let mut position = 1;
        while position < tree.count() {
            match smaller(&tree, position).into_iter().find(is_wrong) {
                Some(found) => tree = found,
                None => position += 1,
            }
        }
        if tree.count() >= before {
            return tree;
        }
    }
}

fn smaller(tree: &Tree, position: usize) -> Vec<Tree> {
    let own = tree.at(position);
    let mut found = vec![];
    if matches!(own.kind, Kind::Statement | Kind::Block) && !own.parts.is_empty() {
        found.push(tree.with(position, None));
    }
    let constants = ["1", "null"].map(|text| Tree::new(Kind::Value, text, []));
    if own.kind == Kind::Value && own.count() > 1 {
        found.extend(constants.iter().map(|constant| tree.with(position, Some(constant))));
    }
    for inner in 1..own.count() {
        let inner = own.at(inner);
        if inner.kind == own.kind && !matches!(own.kind, Kind::Fixed | Kind::Block) && !inner.parts.is_empty() {
            found.push(tree.with(position, Some(inner)));
        }
    }

    found
}
