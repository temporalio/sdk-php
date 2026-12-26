package main

import "testing"

func TestListsOfFunctions(t *testing.T) {
	expectRecords(t, `
-- go.mod --
module example
go 1.23
-- order/run.go --
package order

type Option func(int)

type Options []Option

func (o *Options) Add(option Option) { *o = append(*o, option) }
func (o Options) All() []Option      { return o }

func a(int) {}
func b(int) {}
func c(int) {}

var Default = []Option{a}

func New(options ...Option) {
	for _, option := range options {
		option(1)
	}
	options[0](1)
	New(options...)
	New(options[1:]...)
}

func Lists(given []Option) {
	New(given...)
	New([]Option{a, b}...)
	New(append(given, c)...)
	New()

	var list []Option
	list = append(list, a)
	list[0] = b
	list[0](1)

	var copied = make([]Option, 1)
	copy(copied, list)
	copied[0](1)

	for _, option := range Default {
		option(1)
	}
	for _, option := range []Option{a, b} {
		option(1)
	}
	[2]Option{a, c}[1](1)
}

func Maps() {
	byName := map[string]Option{"a": a}
	byName["b"] = b
	byName["b"](1)
	fill(byName)
}

func fill(byName map[string]Option) { byName["c"] = c }

func Methods() {
	var all, read Options
	all.Add(a)
	all[0](1)
	read.All()
	read[0](1)
	read.All()[0](1)
}
`, `
own (*example/order.Options).Add order/run.go:7 <example/order.Option>
    7 stored into value parameter 0 of (*example/order.Options).Add + unknown value | func (o *Options) Add(option Option) { *o = append(*o, option) }
own (example/order.Options).All order/run.go:8
    8 stored into result unknown value | func (o Options) All() []Option      { return o }
own example/order.a order/run.go:10 <int>
own example/order.b order/run.go:11 <int>
own example/order.c order/run.go:12 <int>
own example/order.New order/run.go:16 <[]example/order.Option>
    18 option -> parameter 0 of example/order.New | option(1)
    20 options[0] -> parameter 0 of example/order.New | options[0](1)
    21 example/order.New -> [example/order.New] (0: parameter 0 of example/order.New) | New(options...)
    22 example/order.New -> [example/order.New] (0: parameter 0 of example/order.New) | New(options[1:]...)
own example/order.Lists order/run.go:25 <[]example/order.Option>
    26 example/order.New -> [example/order.New] (0: parameter 0 of example/order.Lists) | New(given...)
    27 example/order.New -> [example/order.New] (0: [example/order.a, example/order.b]) | New([]Option{a, b}...)
    28 example/order.New -> [example/order.New] (0: [example/order.c] + parameter 0 of example/order.Lists) | New(append(given, c)...)
    29 example/order.New -> [example/order.New] | New()
    34 list[0] -> [example/order.a, example/order.b] | list[0](1)
    38 copied[0] -> [example/order.a, example/order.b] | copied[0](1)
    41 option -> [example/order.a] | option(1)
    44 option -> [example/order.a, example/order.b] | option(1)
    46 [2]Option{…}[1] -> [example/order.a, example/order.c] | [2]Option{a, c}[1](1)
own example/order.Maps order/run.go:49
    52 byName["b"] -> [example/order.a, example/order.b] + unknown element | byName["b"](1)
    53 example/order.fill -> [example/order.fill] (0: [example/order.a, example/order.b] + unknown element) | fill(byName)
own example/order.fill order/run.go:56 <map[string]example/order.Option>
own example/order.Methods order/run.go:58
    60 (*example/order.Options).Add -> [(*example/order.Options).Add] (0: [example/order.a]) | all.Add(a)
    61 all[0] -> unknown element | all[0](1)
    62 (example/order.Options).All -> [(example/order.Options).All] | read.All()
    63 read[0] -> nothing | read[0](1)
    64 read.All()[0] -> result 0 of (example/order.Options).All | read.All()[0](1)
    64 (example/order.Options).All -> [(example/order.Options).All] | read.All()[0](1)
own example/order.Default order/run.go:14
`)
}
