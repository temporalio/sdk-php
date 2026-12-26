package main

import (
	"go/ast"
	"go/token"
	"go/types"
	"strings"
)

const longestText = 1000

type walker struct {
	unit     *unit
	info     *types.Info
	source   source
	function *function
	ignored  bool
	seen     map[ast.Node]bool
	closures map[*ast.FuncLit]*function
}

func (w *walker) Visit(node ast.Node) ast.Visitor {
	if node == nil {
		return nil
	}
	if !w.ignored && w.source.ignored[node] {
		inner := *w
		inner.ignored = true
		w = &inner
	}
	switch node := node.(type) {
	case *ast.FuncLit:
		w.storeUnseen(node, node)
		inner := *w
		inner.function = w.closure(node)
		return &inner
	case *ast.SelectorExpr:
		w.storeUnseen(node, node.Sel)
	case *ast.Ident:
		w.storeUnseen(node, node)
		w.readVariable(node)
	case *ast.CallExpr:
		w.call(node)
	case *ast.AssignStmt:
		w.assign(node.Lhs, node.Rhs)
	case *ast.ValueSpec:
		names := make([]ast.Expr, len(node.Names))
		for i, name := range node.Names {
			names[i] = name
		}
		w.assign(names, node.Values)
	case *ast.CompositeLit:
		w.composite(node)
	case *ast.ReturnStmt:
		w.results(node)
	case *ast.CaseClause:
		if variable, _ := w.info.Implicits[node].(*types.Var); variable != nil && isFunction(variable.Type()) {
			w.unit.hold(variable, notKnown("value"))
		}
	case *ast.GoStmt:
		w.construct(goStatement, node.Pos())
	case *ast.SendStmt:
		w.construct(channelSend, node.Arrow)
		if channel, _ := underlying(w.typeOf(node.Chan)).(*types.Chan); channel != nil {
			w.store(node.Value, "channel", channel.Elem())
		}
	case *ast.UnaryExpr:
		w.unary(node)
	case *ast.RangeStmt:
		w.iterate(node)
	case *ast.TypeSpec:
		w.declareType(node)
	case *ast.StructType:
		if !w.seen[node] {
			w.unit.concrete = append(w.unit.concrete, w.typeOf(node))
		}
	}
	return w
}

func (w *walker) closure(literal *ast.FuncLit) *function {
	if known := w.closures[literal]; known != nil {
		return known
	}
	signature, _ := w.typeOf(literal).(*types.Signature)
	closure := w.unit.add(&function{
		container: w.function,
		place:     w.unit.place(literal.Pos()),
		signature: signature,
	})
	w.function.closures = append(w.function.closures, closure)
	w.closures[literal] = closure
	return closure
}

func (w *walker) declareType(spec *ast.TypeSpec) {
	w.seen[spec.Type] = true
	if object, _ := w.info.Defs[spec.Name].(*types.TypeName); object != nil && !object.IsAlias() && !isInterface(object.Type()) {
		w.unit.concrete = append(w.unit.concrete, object.Type())
	}
}

func (w *walker) typeOf(expression ast.Expr) types.Type {
	return w.info.TypeOf(expression)
}

func (w *walker) row(position token.Pos) row {
	line := w.unit.place(position).line
	found := row{line: line, ignored: w.ignored}
	if w.unit.origin == own {
		file := w.unit.files.File(position)
		start := file.Offset(file.LineStart(line))
		text, _, _ := strings.Cut(string(w.source.text[start:min(start+longestText, len(w.source.text))]), "\n")
		found.text = strings.TrimSpace(text)
	}
	return found
}

func (w *walker) readVariable(name *ast.Ident) {
	variable, _ := w.info.ObjectOf(name).(*types.Var)
	if variable == nil || variable.Pkg() == nil {
		return
	}
	if read := w.unit.program.byPath[variable.Pkg().Path()].variables[variable]; read != nil {
		w.addCall(call{row: w.row(name.Pos()), target: aFunction(read)})
	}
}

func (w *walker) addCall(added call) {
	w.function.calls = append(w.function.calls, added)
}

func (w *walker) call(node *ast.CallExpr) {
	called := w.info.Types[node.Fun]
	switch {
	case called.Type == nil || called.Type == types.Typ[types.Invalid]:
		return
	case called.IsType():
		if isInterface(called.Type) && len(node.Args) == 1 {
			w.store(node.Args[0], "interface", called.Type)
		}
		return
	case called.IsBuiltin():
		if name := lastName(node.Fun); name != nil && name.Name == "append" {
			for _, argument := range node.Args {
				w.store(argument, "element", nil)
			}
		}
		return
	}
	added := call{row: w.row(callPosition(node.Fun)), target: w.value(node.Fun)}
	if !w.isDirect(node.Fun) || len(added.target.functions) == 0 {
		added.name = types.ExprString(node.Fun)
	}
	signature, _ := called.Type.Underlying().(*types.Signature)
	added.arguments = w.arguments(node, signature)
	w.addCall(added)
}

func (w *walker) arguments(node *ast.CallExpr, signature *types.Signature) []argument {
	var arguments []argument
	first := 0
	if selector, _ := ast.Unparen(node.Fun).(*ast.SelectorExpr); selector != nil {
		if selection := w.info.Selections[selector]; selection != nil && selection.Kind() == types.MethodExpr {
			first = 1
		}
	}
	for i, expression := range node.Args {
		if i < first || !isFunction(w.typeOf(expression)) {
			continue
		}
		position := i
		if signature != nil && signature.Variadic() {
			position = min(i, signature.Params().Len()-1)
		}
		given := argument{position - first, w.value(expression)}
		if last := len(arguments) - 1; last >= 0 && arguments[last].position == given.position {
			arguments[last].value = arguments[last].value.join(given.value)
		} else {
			arguments = append(arguments, given)
		}
	}
	return arguments
}

func (w *walker) isDirect(called ast.Expr) bool {
	switch called := ast.Unparen(called).(type) {
	case *ast.FuncLit:
		return true
	case *ast.IndexExpr:
		return w.isDirect(called.X)
	case *ast.IndexListExpr:
		return w.isDirect(called.X)
	default:
		name := lastName(called)
		return name != nil && isDeclared(w.info.Uses[name])
	}
}

func isDeclared(object types.Object) bool {
	_, is := object.(*types.Func)
	return is
}

func lastName(expression ast.Expr) *ast.Ident {
	switch expression := ast.Unparen(expression).(type) {
	case *ast.Ident:
		return expression
	case *ast.SelectorExpr:
		return expression.Sel
	}
	return nil
}

func callPosition(called ast.Expr) token.Pos {
	switch called := ast.Unparen(called).(type) {
	case *ast.SelectorExpr:
		return called.Sel.Pos()
	case *ast.IndexExpr:
		return callPosition(called.X)
	case *ast.IndexListExpr:
		return callPosition(called.X)
	default:
		return called.Pos()
	}
}
