package main

import "testing"

const allKinds = `
-- go.mod --
module example
go 1.23
-- order/run.go --
package order

type Context = Base
type Base interface{ Done() }

type Store interface{ Load(func()) }

type File struct{ check func() }

func (f File) Load(then func()) { f.check() }

func Run(ctx Context, store Store, id string) (error, func()) {
	store.Load(func() { ctx.Done() })
	//workflowcheck:ignore
	helper()
	_, stop := Run(ctx, store, "<&>")
	stop()
	go undefined()
	_ = File{helper}
	return nil, helper
}

func helper() {}
`

const recordsOfAllKinds = `{"ir":1,"language":"go"}
{"error":{"package":"example/order","file":"order/run.go","line":18,"text":"undefined: undefined"}}
{"function":{"name":"(example/order.File).Load","package":"example/order","origin":"own","file":"order/run.go","line":10,"parameters":[["func()"]]}}
{"call":{"caller":0,"name":"f.check","line":10,"text":"func (f File) Load(then func()) { f.check() }","target":{"unknown":"field"}}}
{"function":{"name":"example/order.Run","package":"example/order","origin":"own","file":"order/run.go","line":12,"parameters":[["example/order.Context","example/order.Base"],["example/order.Store"],["string"]]}}
{"call":{"caller":1,"name":"(example/order.Store).Load","line":13,"text":"store.Load(func() { ctx.Done() })","target":{"functions":[4]},"arguments":[{"position":0,"functions":[3]}]}}
{"call":{"caller":1,"name":"example/order.helper","line":15,"text":"helper()","target":{"functions":[2]},"ignored":true}}
{"call":{"caller":1,"name":"example/order.Run","line":16,"text":"_, stop := Run(ctx, store, \"<&>\")","target":{"functions":[1]}}}
{"call":{"caller":1,"name":"stop","line":17,"text":"stop()","target":{"results":[[1,1]]}}}
{"call":{"caller":1,"name":"go statement","line":18,"text":"go undefined()","target":{"functions":[5]}}}
{"stored":{"caller":1,"into":"field","package":"example/order","line":19,"text":"_ = File{helper}","value":{"functions":[2]}}}
{"stored":{"caller":1,"into":"result","position":1,"line":20,"text":"return nil, helper","value":{"functions":[2]}}}
{"function":{"name":"example/order.helper","package":"example/order","origin":"own","file":"order/run.go","line":23}}
{"function":{"name":"example/order.Run:13","package":"example/order","origin":"own","file":"order/run.go","line":13,"container":1}}
{"call":{"caller":3,"name":"(example/order.Base).Done","line":13,"text":"store.Load(func() { ctx.Done() })","target":{"functions":[6]}}}
{"function":{"name":"(example/order.Store).Load","package":"example/order","origin":"own","file":"order/run.go","line":6,"interface":"example/order.Store","implementations":[0]}}
{"function":{"name":"go statement","package":"","origin":"standard"}}
{"function":{"name":"(example/order.Base).Done","package":"example/order","origin":"own","file":"order/run.go","line":4,"interface":"example/order.Context","implementations":[]}}
`

func TestFormatOfTheRecords(t *testing.T) {
	enterProject(t, allKinds)
	expectText(t, output(t), recordsOfAllKinds)
}

func TestTheOutputIsTheSameInEachRun(t *testing.T) {
	enterProject(t, `
-- go.mod --
module example
go 1.23
-- run.go --
package main

import "net/http"

func main() { http.ListenAndServe("", nil) }
`)
	first := output(t)
	for range 3 {
		if output(t) != first {
			t.Fatal("two runs give different records")
		}
	}
}

func TestAProjectWithAProfileHasEachPackageOneTime(t *testing.T) {
	enterProject(t, `
-- go.mod --
module example
go 1.23
-- default.pgo --
profile
-- main.go --
package main

import "example/order"

func main() { order.Run() }
-- other/main.go --
package main

import "example/order"

func main() { order.Run() }
-- order/run.go --
package order

func Run() {}
`)
	expectText(t, output(t), `{"ir":1,"language":"go"}
{"function":{"name":"example/order.Run","package":"example/order","origin":"own","file":"order/run.go","line":3}}
{"function":{"name":"example.main","package":"example","origin":"own","file":"main.go","line":5}}
{"call":{"caller":1,"name":"example/order.Run","line":5,"text":"func main() { order.Run() }","target":{"functions":[0]}}}
{"function":{"name":"example/other.main","package":"example/other","origin":"own","file":"other/main.go","line":5}}
{"call":{"caller":2,"name":"example/order.Run","line":5,"text":"func main() { order.Run() }","target":{"functions":[0]}}}
`)
}
