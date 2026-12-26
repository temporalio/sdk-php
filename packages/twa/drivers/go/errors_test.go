package main

import (
	"os"
	"testing"
)

func TestPackagesWithAnError(t *testing.T) {
	enterProject(t, `
-- go.mod --
module example
go 1.24
-- broken/run.go --
package broken

import "example.org/missing"

func Run() {
	missing.Do()
	other()
}

func other() {}
-- order/run.go --
package order

func Run() {
	other()
	price := undefined
}

func other() {}
-- syntax/run.go --
package syntax

func other() {}

func Run() {
	other()
	if {
}
`)
	expectText(t, described(parsed(t, output(t))), `
error example.org/missing broken/run.go:3 no required module provides package example.org/missing; to add it:
	go get example.org/missing
error example/broken broken/run.go:3 could not import example.org/missing (the package example.org/missing is not there)
error example/order order/run.go:5 undefined: undefined
error example/syntax syntax/run.go:7 missing condition in if statement
own example/broken.Run broken/run.go:5
    7 example/broken.other -> [example/broken.other] | other()
own example/broken.other broken/run.go:10
own example/order.Run order/run.go:3
    4 example/order.other -> [example/order.other] | other()
own example/order.other order/run.go:8
own example/syntax.other syntax/run.go:3
own example/syntax.Run syntax/run.go:5
    6 example/syntax.other -> [example/syntax.other] | other()
`)
}

func TestProjectsThatGoCannotRead(t *testing.T) {
	expectFailure(t, `
-- go.mod --
modul example
`, "go list cannot read the project: go: errors parsing go.mod:\ngo.mod:1: unknown directive: modul")
	expectFailure(t, `
-- go.mod --
module example
go 1.24
`, `go list finds no Go package: go: warning: "./..." matched no packages`)
}

func expectFailure(t *testing.T, project, message string) {
	t.Helper()
	enterProject(t, project)
	err := run(os.Stderr, nil)
	if err == nil || err.Error() != message {
		t.Errorf("the error is %v, expected %s", err, message)
	}
}

func TestWorkspaceWithoutAModuleInItsFolder(t *testing.T) {
	enterProject(t, `
-- go.work --
go 1.24
use ./order
use ./shop
-- order/go.mod --
module example/order
go 1.24
-- order/run.go --
package order

func Run() {}
-- shop/go.mod --
module example/shop
go 1.24
-- shop/deep/run.go --
package deep

import "example/order"

func Run() { order.Run() }
-- other/go.mod --
module example/other
go 1.24
-- other/run.go --
package other
`)
	t.Setenv("GOWORK", "")
	expectText(t, described(parsed(t, output(t))), `
own example/order.Run order/run.go:3
own example/shop/deep.Run shop/deep/run.go:5
    5 example/order.Run -> [example/order.Run] | func Run() { order.Run() }
`)
}
