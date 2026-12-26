package main

import (
	"go/types"
	"runtime"
	"sync"
)

type program struct {
	units      []*unit
	byPath     map[string]*unit
	variables  map[string]bool
	constructs map[string]*function
	interfaces interfaces
}

func newProgram(packages []*listedPackage, variables []string) *program {
	p := &program{
		byPath:     map[string]*unit{},
		variables:  map[string]bool{},
		constructs: map[string]*function{},
		interfaces: interfaces{methods: map[string][]*function{}, fitting: map[string][]fitting{}},
	}
	for _, name := range variables {
		p.variables[name] = true
	}
	for _, name := range constructNames {
		p.constructs[name] = &function{name: name, origin: standard}
	}
	for _, listed := range packages {
		u := newUnit(p, listed)
		p.units = append(p.units, u)
		p.byPath[listed.ImportPath] = u
	}
	return p
}

func (p *program) read() {
	free := make(chan struct{}, runtime.GOMAXPROCS(0))
	var all sync.WaitGroup
	for _, u := range p.units {
		all.Add(1)
		go func() {
			defer all.Done()
			defer close(u.isRead)
			for _, path := range u.listed.Imports {
				if imported := p.byPath[path]; imported != nil {
					<-imported.isRead
				}
			}
			free <- struct{}{}
			u.read()
			<-free
		}()
	}
	all.Wait()
}

func (p *program) declared(object *types.Func) *function {
	object = object.Origin()
	if object.Pkg() == nil {
		return nil
	}
	return p.byPath[object.Pkg().Path()].functions[object]
}
