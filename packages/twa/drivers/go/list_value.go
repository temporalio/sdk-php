package main

import (
	"go/ast"
	"go/types"
)

func (w *walker) element(list ast.Expr) value {
	if !holdsFunctions(w.typeOf(list)) {
		return notKnown("element")
	}
	if variable := w.variable(list); variable != nil {
		return value{variables: []*types.Var{variable}}
	}
	found := w.value(list)
	if found.unknown != "" {
		found.unknown = "element"
	}
	return found
}

func (w *walker) elements(literal *ast.CompositeLit) value {
	w.seen[literal] = true
	var found value
	for _, element := range literal.Elts {
		if pair, _ := element.(*ast.KeyValueExpr); pair != nil {
			element = pair.Value
		}
		found = found.join(w.value(element))
	}
	return found
}

func (w *walker) valueOfBuiltin(node *ast.CallExpr) value {
	w.seen[node] = true
	switch nameOfBuiltin(node) {
	case "append":
		var found value
		for _, argument := range node.Args {
			found = found.join(w.value(argument))
		}
		return found
	case "make":
		return value{}
	}
	return notKnown("value")
}

func nameOfBuiltin(node *ast.CallExpr) string {
	if name := lastName(node.Fun); name != nil {
		return name.Name
	}
	return ""
}

func (w *walker) callBuiltin(node *ast.CallExpr) {
	switch name := nameOfBuiltin(node); {
	case name == "copy" && len(node.Args) == 2:
		if variable := w.variable(node.Args[0]); variable != nil && holdsFunctions(variable.Type()) {
			w.unit.hold(variable, w.value(node.Args[1]))
		}
	case name == "append" && !w.seen[node]:
		if list, _ := underlying(w.typeOf(node)).(*types.Slice); list != nil {
			for _, argument := range node.Args[1:] {
				w.store(argument, "element", list.Elem())
			}
		}
	}
}

func (w *walker) giveReceiver(receiver ast.Expr, method *types.Func) {
	variable := w.variable(receiver)
	if variable == nil || !holdsFunctions(variable.Type()) {
		return
	}
	declared := method.Signature().Recv().Type()
	if isMap(declared) || pointed(declared) != declared {
		w.unit.hold(variable, notKnown("element"))
	}
}
