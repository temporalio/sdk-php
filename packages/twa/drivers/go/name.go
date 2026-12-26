package main

import "fmt"

func (f *function) fullName() string {
	if f.container == nil {
		return f.name
	}
	if f.name == "" {
		f.name = fmt.Sprintf("%s:%d", f.container.fullName(), f.place.line)
		for _, other := range f.container.closures {
			if other != f && other.place.line == f.place.line {
				f.name += fmt.Sprintf(".%d", f.place.column)
				break
			}
		}
	}
	return f.name
}
