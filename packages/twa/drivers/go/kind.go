package main

import "go/types"

func isFunction(t types.Type) bool {
	_, is := underlying(t).(*types.Signature)
	return is
}

func holdsFunctions(t types.Type) bool {
	switch t := underlying(t).(type) {
	case *types.Signature:
		return true
	case *types.Slice:
		return isFunction(t.Elem())
	case *types.Array:
		return isFunction(t.Elem())
	case *types.Map:
		return isFunction(t.Elem())
	}
	return false
}

func isInterface(t types.Type) bool {
	return t != nil && types.IsInterface(t)
}

func isMap(t types.Type) bool {
	_, is := underlying(t).(*types.Map)
	return is
}

func pointed(t types.Type) types.Type {
	if pointer, _ := t.Underlying().(*types.Pointer); pointer != nil {
		return pointer.Elem()
	}
	return t
}

func underlying(t types.Type) types.Type {
	if t == nil {
		return nil
	}
	return t.Underlying()
}
