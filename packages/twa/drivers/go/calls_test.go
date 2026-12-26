package main

import "testing"

func TestFixedCalls(t *testing.T) {
	expectRecords(t, `
-- go.mod --
module example
go 1.24
-- order/run.go --
package order

type Box[T any] struct{ item T }

func (b *Box[T]) Item() T { return b.item }

type Base struct{}

func (Base) Load() {}

type Order struct {
	Base
	box Box[int]
}

func (o Order) Pay() { o.Load() }

func first[T any](items []T) T { return items[0] }

func Run(order *Order) {
	order.Pay()
	order.box.Item()
	first([]int{1})
	first[string](nil)
	Order.Pay(*order)
	helper(1,
		2)
}

func helper(int, int) {}
`, `
own (*example/order.Box[T]).Item order/run.go:5
own (example/order.Base).Load order/run.go:9
own (example/order.Order).Pay order/run.go:16
    16 (example/order.Base).Load -> [(example/order.Base).Load] | func (o Order) Pay() { o.Load() }
own example/order.first order/run.go:18 <[]T>
own example/order.Run order/run.go:20 <*example/order.Order>
    21 (example/order.Order).Pay -> [(example/order.Order).Pay] | order.Pay()
    22 (*example/order.Box[T]).Item -> [(*example/order.Box[T]).Item] | order.box.Item()
    23 example/order.first -> [example/order.first] | first([]int{1})
    24 example/order.first -> [example/order.first] | first[string](nil)
    25 (example/order.Order).Pay -> [(example/order.Order).Pay] | Order.Pay(*order)
    26 example/order.helper -> [example/order.helper] | helper(1,
own example/order.helper order/run.go:30 <int> <int>
`)
}

func TestClosures(t *testing.T) {
	expectRecords(t, `
-- go.mod --
module example
go 1.24
-- order/run.go --
package order

var Handler = func(name string) {
	func() {}()
}

func Run() {
	func(given func()) { given() }(func() {})
	defer func() {
		func() {}()
	}()
	go func() {}()
	never := func() { Run() }
	_ = never
}
`, `
own example/order.Run order/run.go:7
    8 example/order.Run:8.2 -> [example/order.Run:8.2] (0: [example/order.Run:8.33]) | func(given func()) { given() }(func() {})
    9 example/order.Run:9 -> [example/order.Run:9] | defer func() {
    12 go statement -> [go statement] | go func() {}()
    12 example/order.Run:12 -> [example/order.Run:12] | go func() {}()
own example/order.Handler order/run.go:3
own example/order.Handler:3 order/run.go:3 in example/order.Handler <string>
    4 example/order.Handler:3:4 -> [example/order.Handler:3:4] | func() {}()
own example/order.Handler:3:4 order/run.go:4 in example/order.Handler:3
own example/order.Run:8.2 order/run.go:8 in example/order.Run <func()>
    8 given -> parameter 0 of example/order.Run:8.2 | func(given func()) { given() }(func() {})
own example/order.Run:8.33 order/run.go:8 in example/order.Run
own example/order.Run:9 order/run.go:9 in example/order.Run
    10 example/order.Run:9:10 -> [example/order.Run:9:10] | func() {}()
own example/order.Run:9:10 order/run.go:10 in example/order.Run:9
own example/order.Run:12 order/run.go:12 in example/order.Run
own example/order.Run:13 order/run.go:13 in example/order.Run
    13 example/order.Run -> [example/order.Run] | never := func() { Run() }
`)
}

func TestConstructsAndPackageVariables(t *testing.T) {
	expectRecords(t, `
-- go.mod --
module example
go 1.24
-- order/run.go --
package order

import "example/log"

type Names map[string]int
type Alias = map[string]int

func Run(queue chan int, names Names, alias Alias, list []int, steps func(func(int) bool)) {
	go other()
	queue <- 1
	<-queue
	select {
	case v := <-queue:
		_ = v
	case queue <- 2:
	default:
	}
	for range queue {
	}
	for range names {
	}
	for range alias {
	}
	for range list {
	}
	for range steps {
	}
	log.Output.Write()
	log.Other.Write()
	_ = log.Writer{Output: 1}
}

func Generic[M ~map[K]V, K comparable, V any, C chan V](m M, c C) {
	for range m {
	}
	for range c {
	}
}

func other() {}
-- log/log.go --
package log

type Writer struct{ Output int }

func (Writer) Write() {}

var Output, Other Writer
`, `
own (example/log.Writer).Write log/log.go:5
own example/order.Run order/run.go:8 <chan int> <example/order.Names> <example/order.Alias = map[string]int> <[]int> <func(func(int) bool)>
    9 go statement -> [go statement] | go other()
    9 example/order.other -> [example/order.other] | go other()
    10 channel send -> [channel send] | queue <- 1
    11 channel receive -> [channel receive] | <-queue
    13 channel receive -> [channel receive] | case v := <-queue:
    15 channel send -> [channel send] | case queue <- 2:
    18 channel range -> [channel range] | for range queue {
    20 map range -> [map range] | for range names {
    22 map range -> [map range] | for range alias {
    26 steps -> parameter 4 of example/order.Run | for range steps {
    28 (example/log.Writer).Write -> [(example/log.Writer).Write] | log.Output.Write()
    28 example/log.Output -> [example/log.Output] | log.Output.Write()
    29 (example/log.Writer).Write -> [(example/log.Writer).Write] | log.Other.Write()
own example/order.Generic order/run.go:33 <M> <C>
    34 map range -> [map range] | for range m {
    36 channel range -> [channel range] | for range c {
own example/order.other order/run.go:40
own example/log.Output log/log.go:7
`, "example/log.Output")
}

func TestIgnoredCalls(t *testing.T) {
	expectRecords(t, `
-- go.mod --
module example
go 1.24
-- order/run.go --
package order

func a()       {}
func b(func()) {}

func Run() {
	a()
	a() //workflowcheck:ignore
	//workflowcheck:ignore
	b(func() {
		a()
	})
	a()
	//workflowcheck:ignore because the order is not important
	for range map[string]int{} {
		a()
	}
	a()
}

// All is ignored.
//
//workflowcheck:ignore
func All() {
	a()
}
`, `
own example/order.a order/run.go:3
own example/order.b order/run.go:4 <func()>
own example/order.Run order/run.go:6
    7 example/order.a -> [example/order.a] | a()
    8 example/order.a -> [example/order.a] ignored | a() //workflowcheck:ignore
    10 example/order.b -> [example/order.b] (0: [example/order.Run:10]) ignored | b(func() {
    13 example/order.a -> [example/order.a] | a()
    15 map range -> [map range] ignored | for range map[string]int{} {
    16 example/order.a -> [example/order.a] ignored | a()
    18 example/order.a -> [example/order.a] | a()
own example/order.All order/run.go:24
    25 example/order.a -> [example/order.a] ignored | a()
own example/order.Run:10 order/run.go:10 in example/order.Run
    11 example/order.a -> [example/order.a] ignored | a()
`)
}

func TestOnlyReachableFunctions(t *testing.T) {
	expectRecords(t, `
-- go.mod --
module example
go 1.24
require example.org/lib v0.0.0
replace example.org/lib => ./lib
-- lib/go.mod --
module example.org/lib
go 1.24
-- lib/lib.go --
package lib

type Store interface{ Load() }

type File struct{}

func (File) Load() { read() }

func (File) Unused() { NotUsed() }

func read() {}

func Used(store Store) { store.Load() }

func NotUsed() {}
-- order/run.go --
package order

import "example.org/lib"

func Run() { lib.Used(lib.File{}) }
`, `
own example/order.Run order/run.go:5
    5 example.org/lib.Used -> [example.org/lib.Used] | func Run() { lib.Used(lib.File{}) }
module example.org/lib.Used example.org/lib/lib.go:13
    13 (example.org/lib.Store).Load -> [(example.org/lib.Store).Load]
module (example.org/lib.Store).Load example.org/lib/lib.go:3 of example.org/lib.Store is [(example.org/lib.File).Load]
module (example.org/lib.File).Load example.org/lib/lib.go:7
    7 example.org/lib.read -> [example.org/lib.read]
module example.org/lib.read example.org/lib/lib.go:11
`)
}
