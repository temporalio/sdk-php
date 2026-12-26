package main

import "go/types"

const (
	own      = "own"
	standard = "standard"
	module   = "module"
)

type function struct {
	name      string
	path      string
	origin    string
	place     place
	container *function
	signature *types.Signature
	method    *interfaceMethod
	closures  []*function
	calls     []call
	stored    []stored
}

type parameter struct {
	function *function
	position int
}

type result struct {
	function *function
	position int
}

type value struct {
	functions []*function
	variables []*types.Var
	results   []result
	unknown   string
}

type argument struct {
	position int
	value    value
}

type row struct {
	line    int
	text    string
	ignored bool
}

type call struct {
	row
	name      string
	target    value
	arguments []argument
}

type stored struct {
	row
	into     string
	path     string
	position int
	value    value
}

func (s *stored) isKept(hasFunction bool) bool {
	return hasFunction || s.into == "result"
}

func (f *function) isInside(outer *function) bool {
	for ; f != nil; f = f.container {
		if f == outer {
			return true
		}
	}
	return false
}

func aFunction(f *function) value {
	return value{functions: []*function{f}}
}

func notKnown(code string) value {
	return value{unknown: code}
}

func (v value) join(other value) value {
	joined := value{
		functions: append(v.functions[:len(v.functions):len(v.functions)], other.functions...),
		variables: append(v.variables[:len(v.variables):len(v.variables)], other.variables...),
		results:   append(v.results[:len(v.results):len(v.results)], other.results...),
		unknown:   v.unknown,
	}
	if joined.unknown == "" {
		joined.unknown = other.unknown
	}
	return joined
}

func (v value) hasFunction() bool {
	return len(v.functions)+len(v.variables)+len(v.results) > 0
}
