package main

import (
	"go/ast"
	"go/token"
	"go/types"
)

func (w *walker) store(expression ast.Expr, into string, destination types.Type) {
	w.storeAt(0, expression, into, destination)
}

func (w *walker) storeAt(position int, expression ast.Expr, into string, destination types.Type) {
	if isFunction(w.typeOf(expression)) {
		w.keep(expression.Pos(), stored{into: into, position: position, value: w.value(expression)}, destination)
	}
}

func (w *walker) storeUnseen(expression ast.Expr, name ast.Node) {
	if identifier, _ := name.(*ast.Ident); identifier != nil && !isDeclared(w.info.Uses[identifier]) {
		return
	}
	if !w.seen[name] {
		w.keep(expression.Pos(), stored{into: "value", value: w.value(expression)}, nil)
	}
}

func (w *walker) keep(at token.Pos, kept stored, destination types.Type) {
	if !kept.value.hasFunction() {
		return
	}
	if isInterface(destination) {
		kept.into = "interface"
	}
	kept.row = w.row(at)
	w.function.stored = append(w.function.stored, kept)
}

func (w *walker) assign(places, expressions []ast.Expr) {
	if len(expressions) == 0 {
		return
	}
	if call, _ := ast.Unparen(expressions[0]).(*ast.CallExpr); call != nil && len(places) > 1 && len(expressions) == 1 {
		w.assignResults(places, call)
		return
	}
	for i, place := range places {
		expression := expressions[min(i, len(expressions)-1)]
		target := w.typeOf(place)
		if name, _ := place.(*ast.Ident); name != nil && name.Name == "_" {
			if isFunction(w.typeOf(expression)) {
				w.value(expression)
			}
		} else if variable := w.variable(place); variable != nil && isFunction(target) {
			w.unit.hold(variable, w.value(expression))
		} else {
			w.store(expression, kindOfPlace(place), target)
		}
	}
}

func (w *walker) assignResults(places []ast.Expr, call *ast.CallExpr) {
	for position, place := range places {
		if variable := w.variable(place); variable != nil && isFunction(variable.Type()) {
			w.unit.hold(variable, w.result(call, position))
		}
	}
}

func (w *walker) variable(place ast.Expr) *types.Var {
	name := lastName(place)
	if name == nil {
		return nil
	}
	if variable, _ := w.info.ObjectOf(name).(*types.Var); variable != nil && !variable.IsField() {
		return variable
	}
	return nil
}

func kindOfPlace(place ast.Expr) string {
	switch ast.Unparen(place).(type) {
	case *ast.SelectorExpr:
		return "field"
	case *ast.IndexExpr:
		return "element"
	}
	return "value"
}

func (w *walker) composite(node *ast.CompositeLit) {
	t := w.typeOf(node)
	if t == nil {
		return
	}
	switch t := pointed(t).Underlying().(type) {
	case *types.Struct:
		for i, element := range node.Elts {
			if pair, _ := element.(*ast.KeyValueExpr); pair != nil {
				w.store(pair.Value, "field", w.typeOf(pair.Key))
			} else if i < t.NumFields() {
				w.store(element, "field", t.Field(i).Type())
			}
		}
	case interface{ Elem() types.Type }:
		for _, element := range node.Elts {
			if pair, _ := element.(*ast.KeyValueExpr); pair != nil {
				element = pair.Value
			}
			w.store(element, "element", t.Elem())
		}
	}
}

func (w *walker) results(node *ast.ReturnStmt) {
	if w.function.signature == nil {
		return
	}
	results := w.function.signature.Results()
	for i := range results.Len() {
		result := results.At(i)
		if len(node.Results) == results.Len() {
			w.storeAt(i, node.Results[i], "result", result.Type())
		} else if isFunction(result.Type()) {
			w.keep(node.Pos(), stored{into: "result", position: i, value: w.returned(node, result, i)}, nil)
		}
	}
}

func (w *walker) returned(node *ast.ReturnStmt, result *types.Var, position int) value {
	if len(node.Results) == 0 {
		return value{variables: []*types.Var{result}}
	}
	if call, _ := ast.Unparen(node.Results[0]).(*ast.CallExpr); call != nil {
		return w.result(call, position)
	}
	return notKnown("value")
}

func (w *walker) unary(node *ast.UnaryExpr) {
	switch node.Op {
	case token.ARROW:
		w.construct(channelReceive, node.OpPos)
	case token.AND:
		if variable := w.variable(node.X); variable != nil && isFunction(variable.Type()) {
			w.unit.hold(variable, notKnown("value"))
			w.store(node.X, "value", nil)
		}
	}
}
