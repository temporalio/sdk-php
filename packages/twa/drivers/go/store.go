package main

import (
	"go/ast"
	"go/token"
	"go/types"
)

func (w *walker) store(expression ast.Expr, into string, destination types.Type) {
	if holdsFunctions(w.typeOf(expression)) {
		w.keep(expression.Pos(), stored{into: into, value: w.value(expression)}, destination)
	}
}

func (w *walker) storeInField(expression ast.Expr, field *types.Var) {
	if holdsFunctions(w.typeOf(expression)) {
		kept := stored{into: "field", value: w.value(expression)}
		if field.Pkg() != nil {
			kept.path = field.Pkg().Path()
		}
		w.keep(expression.Pos(), kept, field.Type())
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
	if isInterface(destination) {
		kept.into = "interface"
	}
	if !kept.isKept(kept.value.hasFunction()) {
		return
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
		if name, _ := place.(*ast.Ident); name != nil && name.Name == "_" {
			if holdsFunctions(w.typeOf(expression)) {
				w.value(expression)
			}
		} else if variable := w.variableOf(place); variable != nil && holdsFunctions(variable.Type()) {
			w.unit.hold(variable, w.value(expression))
		} else if field := w.field(place); field != nil {
			w.storeInField(expression, field)
		} else {
			w.store(expression, kindOfPlace(place), w.typeOf(place))
		}
	}
}

func (w *walker) assignResults(places []ast.Expr, call *ast.CallExpr) {
	for position, place := range places {
		if variable := w.variable(place); variable != nil && holdsFunctions(variable.Type()) {
			w.unit.hold(variable, w.result(call, position))
		}
	}
}

func (w *walker) variableOf(place ast.Expr) *types.Var {
	if index, _ := ast.Unparen(place).(*ast.IndexExpr); index != nil {
		return w.variable(index.X)
	}
	return w.variable(place)
}

func (w *walker) variable(place ast.Expr) *types.Var {
	if named := w.namedVariable(place); named != nil && !named.IsField() {
		return named
	}
	return nil
}

func (w *walker) field(place ast.Expr) *types.Var {
	if named := w.namedVariable(place); named != nil && named.IsField() {
		return named
	}
	return nil
}

func (w *walker) namedVariable(place ast.Expr) *types.Var {
	name := lastName(place)
	if name == nil {
		return nil
	}
	variable, _ := w.info.ObjectOf(name).(*types.Var)
	return variable
}

func kindOfPlace(place ast.Expr) string {
	if _, is := ast.Unparen(place).(*ast.IndexExpr); is {
		return "element"
	}
	return "value"
}

func (w *walker) composite(node *ast.CompositeLit) {
	t := w.typeOf(node)
	if t == nil || w.seen[node] {
		return
	}
	switch t := pointed(t).Underlying().(type) {
	case *types.Struct:
		for i, element := range node.Elts {
			if pair, _ := element.(*ast.KeyValueExpr); pair != nil {
				if field := w.field(pair.Key); field != nil {
					w.storeInField(pair.Value, field)
				}
			} else if i < t.NumFields() {
				w.storeInField(element, t.Field(i))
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
		if result := results.At(i); holdsFunctions(result.Type()) {
			w.keep(node.Pos(), stored{into: "result", position: i, value: w.returned(node, results, i)}, nil)
		} else if len(node.Results) == results.Len() {
			w.store(node.Results[i], "result", result.Type())
		}
	}
}

func (w *walker) returned(node *ast.ReturnStmt, results *types.Tuple, position int) value {
	switch len(node.Results) {
	case 0:
		return value{variables: []*types.Var{results.At(position)}}
	case results.Len():
		return w.value(node.Results[position])
	case 1:
		if call, _ := ast.Unparen(node.Results[0]).(*ast.CallExpr); call != nil {
			return w.result(call, position)
		}
	}
	return notKnown("value")
}

func (w *walker) unary(node *ast.UnaryExpr) {
	switch node.Op {
	case token.ARROW:
		w.construct(channelReceive, node.OpPos)
	case token.AND:
		if variable := w.variable(node.X); variable != nil && holdsFunctions(variable.Type()) {
			w.unit.hold(variable, notKnown("value"))
			w.store(node.X, "value", nil)
		}
	}
}
