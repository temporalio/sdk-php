package main

import "go/types"

type interfaceMethod struct {
	of       types.Type
	object   *types.Func
	concrete []*function
	embedded []*function
	isLinked bool
}

type interfaces struct {
	methods map[string][]*function
	byName  map[string][]*types.MethodSet
	fitting map[string][]fitting
}

type fitting struct {
	of         types.Type
	candidates []*types.MethodSet
}

func newInterfaceMethod(of types.Type, object *types.Func) *function {
	return &function{name: object.FullName(), origin: standard, method: &interfaceMethod{of: of, object: object}}
}

func (i *interfaces) first(method *function) *function {
	key := types.TypeString(method.method.of, nil) + "." + method.method.object.Id()
	for _, known := range i.methods[key] {
		if types.Identical(known.method.of, method.method.of) {
			return known
		}
	}
	i.methods[key] = append(i.methods[key], method)
	return method
}

func (p *program) implementations(method *function) []*function {
	var found []*function
	seen := map[*function]bool{}
	waiting := []*function{method}
	for len(waiting) > 0 {
		next := waiting[0]
		waiting = waiting[1:]
		if seen[next] {
			continue
		}
		seen[next] = true
		p.link(next.method)
		for _, f := range next.method.concrete {
			if !seen[f] {
				seen[f] = true
				found = append(found, f)
			}
		}
		waiting = append(waiting, next.method.embedded...)
	}
	return found
}

func (p *program) link(method *interfaceMethod) {
	if method.isLinked {
		return
	}
	method.isLinked = true
	for _, candidate := range p.candidates(method.of) {
		selection := candidate.Lookup(method.object.Pkg(), method.object.Name())
		object := selection.Obj().(*types.Func)
		if isInterface(object.Signature().Recv().Type()) {
			method.embedded = append(method.embedded, p.interfaces.first(newInterfaceMethod(holder(selection), object)))
		} else if declared := p.declared(object); declared != nil {
			method.concrete = append(method.concrete, declared)
		}
	}
}

func (p *program) candidates(of types.Type) []*types.MethodSet {
	if p.interfaces.byName == nil {
		p.interfaces.byName = p.candidatesByMethod()
	}
	key := types.TypeString(of, nil)
	for _, known := range p.interfaces.fitting[key] {
		if types.Identical(known.of, of) {
			return known.candidates
		}
	}
	found := fitting{of: of}
	wanted, _ := of.Underlying().(*types.Interface)
	for _, candidate := range p.interfaces.rarest(wanted) {
		if hasMethods(candidate, wanted) {
			found.candidates = append(found.candidates, candidate)
		}
	}
	p.interfaces.fitting[key] = append(p.interfaces.fitting[key], found)
	return found.candidates
}

func (p *program) candidatesByMethod() map[string][]*types.MethodSet {
	byName := map[string][]*types.MethodSet{}
	for _, u := range p.units {
		for _, t := range u.concrete {
			if t == nil || t == types.Typ[types.Invalid] {
				continue
			}
			methods := types.NewMethodSet(types.NewPointer(t))
			for i := range methods.Len() {
				id := methods.At(i).Obj().Id()
				byName[id] = append(byName[id], methods)
			}
		}
	}
	return byName
}

func (i *interfaces) rarest(wanted *types.Interface) []*types.MethodSet {
	if wanted == nil || wanted.NumMethods() == 0 {
		return nil
	}
	rarest := i.byName[wanted.Method(0).Id()]
	for m := range wanted.NumMethods() {
		if candidates := i.byName[wanted.Method(m).Id()]; len(candidates) < len(rarest) {
			rarest = candidates
		}
	}
	return rarest
}

func hasMethods(candidate *types.MethodSet, wanted *types.Interface) bool {
	for m := range wanted.NumMethods() {
		method := wanted.Method(m)
		selection := candidate.Lookup(method.Pkg(), method.Name())
		if selection == nil || !isAlike(selection.Type(), method.Type()) {
			return false
		}
	}
	return true
}
