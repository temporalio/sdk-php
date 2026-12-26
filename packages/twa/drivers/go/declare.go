package main

import (
	"go/ast"
	"go/types"
	"strings"
)

func (u *unit) declare(sources []source, info *types.Info) {
	for name := range u.program.variables {
		variable, isThere := strings.CutPrefix(name, u.listed.ImportPath+".")
		if !isThere {
			continue
		}
		if object, _ := u.types.Scope().Lookup(variable).(*types.Var); object != nil {
			f := &function{name: name, path: u.listed.ImportPath, origin: u.origin, place: u.place(object.Pos())}
			u.variables[object] = f
		}
	}
	for _, source := range sources {
		for _, declaration := range source.syntax.Decls {
			declared, _ := declaration.(*ast.FuncDecl)
			if declared == nil {
				continue
			}
			if object, _ := info.Defs[declared.Name].(*types.Func); object != nil {
				u.functions[object] = u.add(&function{
					name:      object.FullName(),
					place:     u.place(declared.Name.Pos()),
					signature: object.Signature(),
				})
			}
		}
	}
}

func (u *unit) add(f *function) *function {
	f.path, f.origin = u.listed.ImportPath, u.origin
	if f.signature != nil {
		for position := range f.signature.Params().Len() {
			if variable := f.signature.Params().At(position); isFunction(variable.Type()) {
				u.parameters[variable] = parameter{f, position}
			}
		}
	}
	u.order = append(u.order, f)
	return f
}

func (u *unit) hold(variable *types.Var, held value) {
	u.holds[variable] = append(u.holds[variable], held)
}

func (u *unit) walk(source source, info *types.Info) {
	w := walker{unit: u, info: info, source: source, seen: map[ast.Node]bool{}, closures: map[*ast.FuncLit]*function{}}
	for _, declaration := range source.syntax.Decls {
		switch declaration := declaration.(type) {
		case *ast.FuncDecl:
			object, _ := info.Defs[declaration.Name].(*types.Func)
			if object == nil {
				continue
			}
			w.function = u.functions[object]
			if receiver := object.Signature().Recv(); receiver != nil && isFunction(receiver.Type()) {
				u.hold(receiver, notKnown("value"))
			}
			ast.Walk(&w, declaration)
		case *ast.GenDecl:
			w.walkDeclaration(declaration)
		}
	}
}

func (w *walker) walkDeclaration(declaration *ast.GenDecl) {
	inner := *w
	inner.ignored = w.source.ignored[declaration]
	for _, spec := range declaration.Specs {
		inner.function = &function{}
		if values, _ := spec.(*ast.ValueSpec); values != nil && len(values.Values) > 0 {
			name := values.Names[0]
			inner.function = w.unit.add(&function{
				name:  w.unit.listed.ImportPath + "." + name.Name,
				place: w.unit.place(name.Pos()),
			})
		}
		ast.Walk(&inner, spec)
	}
}

func isFunction(t types.Type) bool {
	if t == nil {
		return false
	}
	_, is := t.Underlying().(*types.Signature)
	return is
}

func isInterface(t types.Type) bool {
	return t != nil && types.IsInterface(t)
}
