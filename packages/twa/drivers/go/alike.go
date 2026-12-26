package main

import "go/types"

func isAlike(a, b types.Type) bool {
	a, b = types.Unalias(a), types.Unalias(b)
	if isTypeParameter(a) || isTypeParameter(b) || types.Identical(a, b) {
		return true
	}
	switch a := a.(type) {
	case *types.Named:
		b, is := b.(*types.Named)
		return is && a.Obj() == b.Obj() && areAlike(a.TypeArgs(), b.TypeArgs())
	case *types.Pointer:
		b, is := b.(*types.Pointer)
		return is && isAlike(a.Elem(), b.Elem())
	case *types.Slice:
		b, is := b.(*types.Slice)
		return is && isAlike(a.Elem(), b.Elem())
	case *types.Array:
		b, is := b.(*types.Array)
		return is && isAlike(a.Elem(), b.Elem())
	case *types.Chan:
		b, is := b.(*types.Chan)
		return is && isAlike(a.Elem(), b.Elem())
	case *types.Map:
		b, is := b.(*types.Map)
		return is && isAlike(a.Key(), b.Key()) && isAlike(a.Elem(), b.Elem())
	case *types.Signature:
		b, is := b.(*types.Signature)
		return is && a.Variadic() == b.Variadic() && areAlikeVariables(a.Params(), b.Params()) && areAlikeVariables(a.Results(), b.Results())
	}
	return false
}

func isTypeParameter(t types.Type) bool {
	_, is := t.(*types.TypeParam)
	return is
}

func areAlike(a, b *types.TypeList) bool {
	if a.Len() != b.Len() {
		return a.Len() == 0 || b.Len() == 0
	}
	for i := range a.Len() {
		if !isAlike(a.At(i), b.At(i)) {
			return false
		}
	}
	return true
}

func areAlikeVariables(a, b *types.Tuple) bool {
	if a.Len() != b.Len() {
		return false
	}
	for i := range a.Len() {
		if !isAlike(a.At(i).Type(), b.At(i).Type()) {
			return false
		}
	}
	return true
}
