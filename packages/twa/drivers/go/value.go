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
		return w.element(expression.X)
	case *ast.IndexListExpr:
		return w.value(expression.X)
	case *ast.SliceExpr:
		return w.value(expression.X)
	case *ast.CompositeLit:
		return w.elements(expression)
	case *ast.CallExpr:
		return w.called(expression)
	case *ast.UnaryExpr:
		if expression.Op == token.ARROW {
			return notKnown("channel")
		}
	}
	return notKnown("value")
}

func (w *walker) called(node *ast.CallExpr) value {
	switch function := w.info.Types[node.Fun]; {
	case function.IsBuiltin():
		return w.valueOfBuiltin(node)
	case !function.IsType():
		return w.result(node, 0)
	case len(node.Args) == 1 && (holdsFunctions(w.typeOf(node.Args[0])) || w.info.Types[node.Args[0]].IsNil()):
		return w.value(node.Args[0])
	}
	return notKnown("value")
}

func (w *walker) result(node *ast.CallExpr, position int) value {
	if !w.isDirect(node.Fun) {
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
		if isMap(object.Type()) {
			w.unit.hold(object, notKnown("element"))
		}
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
	w.giveReceiver(selector.X, object)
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
