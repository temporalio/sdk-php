package main

import (
	"go/ast"
	"go/token"
	"go/types"
)

const (
	goStatement    = "go statement"
	channelSend    = "channel send"
	channelReceive = "channel receive"
	channelRange   = "channel range"
	mapRange       = "map range"
)

var constructNames = []string{goStatement, channelSend, channelReceive, channelRange, mapRange}

func (w *walker) construct(name string, position token.Pos) {
	w.addCall(call{row: w.row(position), target: aFunction(w.unit.program.constructs[name])})
}

func (w *walker) iterate(node *ast.RangeStmt) {
	t := w.typeOf(node.X)
	if t == nil {
		return
	}
	if name := rangeConstruct(t); name != "" {
		w.construct(name, node.Pos())
	}
	element := w.element
	switch t.Underlying().(type) {
	case *types.Chan:
		element = func(ast.Expr) value { return notKnown("channel") }
	case *types.Signature:
		element = func(ast.Expr) value { return notKnown("value") }
		w.addCall(call{row: w.row(node.X.Pos()), name: types.ExprString(node.X), target: w.value(node.X)})
	}
	for _, place := range []ast.Expr{node.Key, node.Value} {
		if place == nil || !isFunction(w.typeOf(place)) {
			continue
		}
		if variable := w.variable(place); variable != nil {
			w.unit.hold(variable, element(node.X))
		}
	}
}

func rangeConstruct(t types.Type) string {
	switch t := t.Underlying().(type) {
	case *types.Map:
		return mapRange
	case *types.Chan:
		return channelRange
	case *types.Interface:
		for i := range t.NumEmbeddeds() {
			if name := rangeConstruct(t.EmbeddedType(i)); name != "" {
				return name
			}
		}
	case *types.Union:
		for i := range t.Len() {
			if name := rangeConstruct(t.Term(i).Type()); name != "" {
				return name
			}
		}
	}
	return ""
}
