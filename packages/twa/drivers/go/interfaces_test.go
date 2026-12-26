package main

import "testing"

func TestInterfaceMethods(t *testing.T) {
	expectRecords(t, `
-- go.mod --
module example
go 1.24
-- order/store.go --
package order

type Loader interface{ Load() }

type Store interface {
	Loader
	Save()
}

type File struct{}

func (File) Load() {}

type Memory struct{}

func (*Memory) Load() {}
func (*Memory) Save() {}

type Logged struct{ Store }

func (l Logged) Save() { l.Store.Save() }

type Wrong struct{}

func (Wrong) Load(int) {}

type Closer interface{ Close() }

func Run(loader Loader, store Store, closer Closer) {
	loader.Load()
	store.Load()
	store.Save()
	closer.Close()
	Logged{store}.Load()
}
`, `
own (example/order.File).Load order/store.go:12
own (*example/order.Memory).Load order/store.go:16
own (*example/order.Memory).Save order/store.go:17
own (example/order.Logged).Save order/store.go:21
    21 (example/order.Store).Save -> [(example/order.Store).Save] | func (l Logged) Save() { l.Store.Save() }
own (example/order.Wrong).Load order/store.go:25 <int>
own example/order.Run order/store.go:29 <example/order.Loader> <example/order.Store> <example/order.Closer>
    30 (example/order.Loader).Load -> [(example/order.Loader).Load] | loader.Load()
    31 (example/order.Loader).Load -> [(example/order.Loader).Load] | store.Load()
    32 (example/order.Store).Save -> [(example/order.Store).Save] | store.Save()
    33 (example/order.Closer).Close -> [(example/order.Closer).Close] | closer.Close()
    34 (example/order.Loader).Load -> [(example/order.Loader).Load] | Logged{store}.Load()
own (example/order.Store).Save order/store.go:7 of example/order.Store is [(*example/order.Memory).Save, (example/order.Logged).Save]
own (example/order.Loader).Load order/store.go:3 of example/order.Loader is [(example/order.File).Load, (*example/order.Memory).Load]
own (example/order.Loader).Load order/store.go:3 of example/order.Store is [(*example/order.Memory).Load]
own (example/order.Closer).Close order/store.go:27 of example/order.Closer is []
`)
}

func TestGenericInterfaces(t *testing.T) {
	expectRecords(t, `
-- go.mod --
module example
go 1.24
-- order/store.go --
package order

type Store[T any] interface{ Load(id string) (T, error) }

type Numbers struct{}

func (Numbers) Load(string) (int, error) { return 0, nil }

type Texts struct{}

func (Texts) Load(string) (string, error) { return "", nil }

type Any[T any] struct{}

func (*Any[T]) Load(string) (result T, err error) { return }

func Exact(store Store[int]) { store.Load("1") }

func Open[T any](store Store[T]) { store.Load("1") }

func Bound[S Store[string]](store S) { store.Load("1") }
`, `
own (example/order.Numbers).Load order/store.go:7 <string>
own (example/order.Texts).Load order/store.go:11 <string>
own (*example/order.Any[T]).Load order/store.go:15 <string>
own example/order.Exact order/store.go:17 <example/order.Store[int]>
    17 (example/order.Store[int]).Load -> [(example/order.Store[int]).Load] | func Exact(store Store[int]) { store.Load("1") }
own example/order.Open order/store.go:19 <example/order.Store[T]>
    19 (example/order.Store[T]).Load -> [(example/order.Store[T]).Load] | func Open[T any](store Store[T]) { store.Load("1") }
own example/order.Bound order/store.go:21 <S>
    21 (example/order.Store[string]).Load -> [(example/order.Store[string]).Load] | func Bound[S Store[string]](store S) { store.Load("1") }
own (example/order.Store[int]).Load order/store.go:3 of example/order.Store[int] is [(example/order.Numbers).Load, (*example/order.Any[T]).Load]
own (example/order.Store[T]).Load order/store.go:3 of example/order.Store[T] is [(example/order.Numbers).Load, (example/order.Texts).Load, (*example/order.Any[T]).Load]
own (example/order.Store[string]).Load order/store.go:3 of S is [(example/order.Texts).Load, (*example/order.Any[T]).Load]
`)
}

func TestLocalTypesAndTypesWithoutAName(t *testing.T) {
	expectRecords(t, `
-- go.mod --
module example
go 1.24
-- order/run.go --
package order

type Step interface {
	Start()
	Stop()
}

type starts struct{}

func (starts) Start() {}

type stops struct{}

func (stops) Stop() {}

func Run() {
	type both struct {
		starts
		stops
	}
	do(both{})
	do(struct {
		*starts
		stops
	}{})
}

func do(step Step) { step.Start() }
`, `
own (example/order.starts).Start order/run.go:10
own (example/order.stops).Stop order/run.go:14
own example/order.Run order/run.go:16
    21 example/order.do -> [example/order.do] | do(both{})
    22 example/order.do -> [example/order.do] | do(struct {
own example/order.do order/run.go:28 <example/order.Step>
    28 (example/order.Step).Start -> [(example/order.Step).Start] | func do(step Step) { step.Start() }
own (example/order.Step).Start order/run.go:4 of example/order.Step is [(example/order.starts).Start]
`)
}
