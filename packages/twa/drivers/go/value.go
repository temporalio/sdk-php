package main

import (
	"go/ast"
	"go/token"
	"go/types"
)

func (w *walker) value(expression ast.Expr) value {
	switch expression := ast.Unparen(expression).(type) {
	case *ast.FuncLit:
		w.seen[expression] = true
		return aFunction(w.closure(expression))
	case *ast.Ident:
		return w.named(expression)
	case *ast.SelectorExpr:
		return w.selected(expression)
	case *ast.IndexExpr:
		if isFunction(w.typeOf(expression.X)) {
			return w.value(expression.X)
		}
		return notKnown("element")
	case *ast.IndexListExpr:
		return w.value(expression.X)
	case *ast.CallExpr:
		if !w.info.Types[expression.Fun].IsType() {
			return w.result(expression, 0)
		}
		if len(expression.Args) == 0 {
			break
		}
		if isFunction(w.typeOf(expression.Args[0])) || w.info.Types[expression.Args[0]].IsNil() {
			return w.value(expression.Args[0])
		}
	case *ast.UnaryExpr:
		if expression.Op == token.ARROW {
			return notKnown("channel")
		}
	}
	return notKnown("value")
}

func (w *walker) result(node *ast.CallExpr, position int) value {
	if !w.isDirect(node.Fun) || w.info.Types[node.Fun].IsBuiltin() {
		return notKnown("result")
	}
	called := w.value(node.Fun)
	if len(called.functions) == 0 {
		return called
	}
	return value{results: []result{{called.functions[0], position}}}
}

func (w *walker) named(name *ast.Ident) value {
	switch object := w.info.ObjectOf(name).(type) {
	case *types.Func:
		w.seen[name] = true
		if declared := w.unit.program.declared(object); declared != nil {
			return aFunction(declared)
		}
	case *types.Var:
		return value{variables: []*types.Var{object}}
	case *types.Nil:
		return value{}
	}
	return notKnown("value")
}

func (w *walker) selected(selector *ast.SelectorExpr) value {
	selection := w.info.Selections[selector]
	if selection == nil {
		return w.named(selector.Sel)
	}
	object, _ := selection.Obj().(*types.Func)
	if object == nil {
		return notKnown("field")
	}
	if !isInterface(object.Signature().Recv().Type()) {
		return w.named(selector.Sel)
	}
	w.seen[selector.Sel] = true
	return aFunction(newInterfaceMethod(holder(selection), object))
}

func holder(selection *types.Selection) types.Type {
	holder := selection.Recv()
	path := selection.Index()
	for _, field := range path[:len(path)-1] {
		if structure, _ := pointed(holder).Underlying().(*types.Struct); structure != nil {
			holder = structure.Field(field).Type()
		}
	}
	return pointed(holder)
}

func pointed(t types.Type) types.Type {
	if pointer, _ := t.Underlying().(*types.Pointer); pointer != nil {
		return pointer.Elem()
	}
	return t
}

func underlying(t types.Type) types.Type {
	if t == nil {
		return nil
	}
	return t.Underlying()
}
