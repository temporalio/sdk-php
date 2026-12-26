package main

import "testing"

func TestALocalNameHasAllFunctionsThatTheCodePutsIntoIt(t *testing.T) {
	expectRecords(t, `
-- go.mod --
module example
go 1.24
-- order/run.go --
package order

func a() {}
func b() {}
func c() {}

var Hook = a
var never func()

func Run(given func(), any interface{}) (result func()) {
	given()
	local := a
	if any == nil {
		local = b
	}
	local()
	func() {
		given()
		local()
	}()
	var empty func()
	empty()
	copied := local
	copied()
	Hook()
	never()
	switch value := any.(type) {
	case func():
		value()
	}
	seen := a
	change(&seen)
	seen()
	result = b
	result()
	var inner func()
	set := func(f func()) { inner = f }
	set(a)
	inner()
	return
}

func Default(given func()) {
	if given == nil {
		given = c
	}
	given()
}

func change(f *func()) { (*f)() }

type Step func()

func (s Step) Run() { s() }
-- setup/setup.go --
package setup

import "example/order"

func Set() { order.Hook = set }

func set() {}
`, `
own example/order.a order/run.go:3
own example/order.b order/run.go:4
own example/order.c order/run.go:5
own example/order.Run order/run.go:10 <func()> <interface{}>
    11 given -> parameter 0 of example/order.Run | given()
    16 local -> [example/order.a, example/order.b] | local()
    17 example/order.Run:17 -> [example/order.Run:17] | func() {
    22 empty -> nothing | empty()
    24 copied -> [example/order.a, example/order.b] | copied()
    25 Hook -> [example/order.a, example/setup.set] | Hook()
    26 never -> nothing | never()
    29 value -> unknown value | value()
    32 example/order.change -> [example/order.change] | change(&seen)
    33 seen -> [example/order.a] + unknown value | seen()
    35 result -> [example/order.b] | result()
    38 set -> [example/order.Run:37] (0: [example/order.a]) | set(a)
    39 inner -> unknown value | inner()
    32 stored into value [example/order.a] + unknown value | change(&seen)
    40 stored into result [example/order.b] | return
own example/order.Default order/run.go:43 <func()>
    47 given -> [example/order.c] + parameter 0 of example/order.Default | given()
own example/order.change order/run.go:50 <*func()>
    50 (*f) -> unknown value | func change(f *func()) { (*f)() }
own (example/order.Step).Run order/run.go:54
    54 s -> unknown value | func (s Step) Run() { s() }
own example/order.Hook order/run.go:7
own example/order.Run:17 order/run.go:17 in example/order.Run
    18 given -> parameter 0 of example/order.Run | given()
    19 local -> [example/order.a, example/order.b] | local()
own example/order.Run:37 order/run.go:37 in example/order.Run <func()>
own example/setup.Set setup/setup.go:5
own example/setup.set setup/setup.go:7
`)
}

func TestValuesThatAreNotKnown(t *testing.T) {
	expectRecords(t, `
-- go.mod --
module example
go 1.24
-- order/run.go --
package order

type Job struct{ run func() }

func cancel() (int, func()) { return 0, nil }
func get() func()           { return nil }

func Run(job Job, all []func(), byName map[string]func(), queue chan func(), any interface{}) {
	job.run()
	all[0]()
	byName["a"]()
	for _, each := range all {
		each()
	}
	(<-queue)()
	for next := range queue {
		next()
	}
	any.(func())()
	_, stop := cancel()
	stop()
	get()()
	made := get
	made()()
	if found, ok := byName["b"]; ok {
		found()
	}
}
`, `
own example/order.cancel order/run.go:5
own example/order.get order/run.go:6
own example/order.Run order/run.go:8 <example/order.Job> <[]func()> <map[string]func()> <chan func()> <interface{}>
    9 job.run -> unknown field | job.run()
    10 all[0] -> unknown element | all[0]()
    11 byName["a"] -> unknown element | byName["a"]()
    13 each -> unknown element | each()
    15 (<-queue) -> unknown channel | (<-queue)()
    15 channel receive -> [channel receive] | (<-queue)()
    16 channel range -> [channel range] | for next := range queue {
    17 next -> unknown channel | next()
    19 any.(func()) -> unknown value | any.(func())()
    20 example/order.cancel -> [example/order.cancel] | _, stop := cancel()
    21 stop -> result 1 of example/order.cancel | stop()
    22 get() -> result 0 of example/order.get | get()()
    22 example/order.get -> [example/order.get] | get()()
    24 made() -> unknown result | made()()
    24 made -> [example/order.get] | made()()
    26 found -> unknown element | found()
`)
}

func TestGivenFunctions(t *testing.T) {
	expectRecords(t, `
-- go.mod --
module example
go 1.24
-- order/run.go --
package order

type Handler func(int)

type Order struct{}

func (Order) Pay(func()) {}
func (Order) Check()     {}

type Store interface{ Load() }

func each(name string, all ...func()) {}
func one(any interface{}, f func())   {}
func handle(Handler)                  {}
func pay(int)                         {}
func generic[T any](T)                {}

func Run(order Order, store Store, given func()) {
	each("a", order.Check, given, func() {})
	one(order.Check, store.Load)
	one(nil, nil)
	handle(Handler(pay))
	handle(pay)
	handle(generic[int])
	Order.Pay(order, given)
	order.Pay(order.Check)
}
`, `
own (example/order.Order).Pay order/run.go:7 <func()>
own (example/order.Order).Check order/run.go:8
own example/order.each order/run.go:12 <string> <[]func()>
own example/order.one order/run.go:13 <interface{}> <func()>
own example/order.handle order/run.go:14 <example/order.Handler>
own example/order.pay order/run.go:15 <int>
own example/order.generic order/run.go:16 <T>
own example/order.Run order/run.go:18 <example/order.Order> <example/order.Store> <func()>
    19 example/order.each -> [example/order.each] (1: [(example/order.Order).Check, example/order.Run:19] + parameter 2 of example/order.Run) | each("a", order.Check, given, func() {})
    20 example/order.one -> [example/order.one] (0: [(example/order.Order).Check]) (1: [(example/order.Store).Load]) | one(order.Check, store.Load)
    21 example/order.one -> [example/order.one] | one(nil, nil)
    22 example/order.handle -> [example/order.handle] (0: [example/order.pay]) | handle(Handler(pay))
    23 example/order.handle -> [example/order.handle] (0: [example/order.pay]) | handle(pay)
    24 example/order.handle -> [example/order.handle] (0: [example/order.generic]) | handle(generic[int])
    25 (example/order.Order).Pay -> [(example/order.Order).Pay] (0: parameter 2 of example/order.Run) | Order.Pay(order, given)
    26 (example/order.Order).Pay -> [(example/order.Order).Pay] (0: [(example/order.Order).Check]) | order.Pay(order.Check)
own example/order.Run:19 order/run.go:19 in example/order.Run
own (example/order.Store).Load order/run.go:10 of example/order.Store is []
`)
}

func TestStoredFunctions(t *testing.T) {
	expectRecords(t, `
-- go.mod --
module example
go 1.24
-- order/run.go --
package order

type Options struct {
	Run  func()
	Data any
}

func a() {}

func Run(given func(), queue chan func(), options *Options) (int, func()) {
	_ = Options{Run: a, Data: a}
	_ = Options{a, nil}
	_ = []func(){a, given}
	_ = map[string]func(){"a": func() {}}
	options.Run = a
	var list []func()
	list = append(list, a)
	list[0] = a
	queue <- a
	var data any = a
	_ = any(a)
	pointer := &given
	*pointer = a
	options.Run = options.Run
	if data != nil {
		return 0, a
	}
	return 1, func() {}
}

func Named() (n int, f func()) {
	f = a
	return
}

func AsAny() any { return a }

func Again() (int, func()) {
	_ = Options{Run: made()}
	return Run(nil, nil, nil)
}

func made() func() { return nil }

func panics() { panic(a) }
`, `
own example/order.a order/run.go:8
own example/order.Run order/run.go:10 <func()> <chan func()> <*example/order.Options>
    19 channel send -> [channel send] | queue <- a
    11 stored into field [example/order.a] | _ = Options{Run: a, Data: a}
    11 stored into interface [example/order.a] | _ = Options{Run: a, Data: a}
    12 stored into field [example/order.a] | _ = Options{a, nil}
    13 stored into element [example/order.a] | _ = []func(){a, given}
    13 stored into element parameter 0 of example/order.Run + unknown value | _ = []func(){a, given}
    14 stored into element [example/order.Run:14] | _ = map[string]func(){"a": func() {}}
    15 stored into field [example/order.a] | options.Run = a
    17 stored into element [example/order.a] | list = append(list, a)
    18 stored into element [example/order.a] | list[0] = a
    19 stored into channel [example/order.a] | queue <- a
    20 stored into interface [example/order.a] | var data any = a
    21 stored into interface [example/order.a] | _ = any(a)
    22 stored into value parameter 0 of example/order.Run + unknown value | pointer := &given
    23 stored into value [example/order.a] | *pointer = a
    26 stored into result 1 [example/order.a] | return 0, a
    28 stored into result 1 [example/order.Run:28] | return 1, func() {}
own example/order.Named order/run.go:31
    33 stored into result 1 [example/order.a] | return
own example/order.AsAny order/run.go:36
    36 stored into interface [example/order.a] | func AsAny() any { return a }
own example/order.Again order/run.go:38
    39 example/order.made -> [example/order.made] | _ = Options{Run: made()}
    40 example/order.Run -> [example/order.Run] | return Run(nil, nil, nil)
    39 stored into field result 0 of example/order.made | _ = Options{Run: made()}
    40 stored into result 1 result 1 of example/order.Run | return Run(nil, nil, nil)
own example/order.made order/run.go:43
own example/order.panics order/run.go:45
    45 stored into value [example/order.a] | func panics() { panic(a) }
own example/order.Run:14 order/run.go:14 in example/order.Run
own example/order.Run:28 order/run.go:28 in example/order.Run
`)
}
