package main

import (
	"encoding/json"
	"go/types"
	"io"
	"slices"
)

type functionRecord struct {
	Name            string     `json:"name"`
	Package         string     `json:"package"`
	Origin          string     `json:"origin"`
	File            string     `json:"file,omitempty"`
	Line            int        `json:"line,omitempty"`
	Container       *int       `json:"container,omitempty"`
	Parameters      [][]string `json:"parameters,omitempty"`
	Interface       string     `json:"interface,omitempty"`
	Implementations *[]int     `json:"implementations,omitempty"`
}

type valueRecord struct {
	Functions  []int    `json:"functions,omitempty"`
	Parameters [][2]int `json:"parameters,omitempty"`
	Results    [][2]int `json:"results,omitempty"`
	Unknown    string   `json:"unknown,omitempty"`
}

type argumentRecord struct {
	Position int `json:"position"`
	valueRecord
}

type callRecord struct {
	Caller    int              `json:"caller"`
	Name      string           `json:"name"`
	Line      int              `json:"line"`
	Text      string           `json:"text,omitempty"`
	Target    valueRecord      `json:"target"`
	Arguments []argumentRecord `json:"arguments,omitempty"`
	Ignored   bool             `json:"ignored,omitempty"`
}

type storedRecord struct {
	Caller   int         `json:"caller"`
	Into     string      `json:"into"`
	Package  string      `json:"package,omitempty"`
	Position int         `json:"position,omitempty"`
	Line     int         `json:"line"`
	Text     string      `json:"text,omitempty"`
	Value    valueRecord `json:"value"`
	Ignored  bool        `json:"ignored,omitempty"`
}

type errorRecord struct {
	Package string `json:"package"`
	File    string `json:"file,omitempty"`
	Line    int    `json:"line,omitempty"`
	Text    string `json:"text"`
}

type writer struct {
	program    *program
	output     *json.Encoder
	order      []*function
	numbers    map[*function]int
	holds      map[*types.Var][]value
	parameters map[*types.Var]parameter
}

func (p *program) write(output io.Writer) error {
	w := &writer{
		program:    p,
		output:     json.NewEncoder(output),
		numbers:    map[*function]int{},
		holds:      map[*types.Var][]value{},
		parameters: map[*types.Var]parameter{},
	}
	w.output.SetEscapeHTML(false)
	if err := w.output.Encode(struct {
		IR       int    `json:"ir"`
		Language string `json:"language"`
	}{1, "go"}); err != nil {
		return err
	}
	for _, u := range p.units {
		if err := w.unit(u); err != nil {
			return err
		}
	}
	for number := 0; number < len(w.order); number++ {
		if err := w.function(number, w.order[number]); err != nil {
			return err
		}
	}
	return nil
}

func (w *writer) unit(u *unit) error {
	for variable, held := range u.holds {
		w.holds[variable] = append(w.holds[variable], held...)
	}
	for variable, parameter := range u.parameters {
		w.parameters[variable] = parameter
	}
	if u.origin == own {
		for _, f := range u.order {
			w.number(f)
		}
	}
	if u.failure == nil {
		return nil
	}
	return w.record("error", errorRecord{u.listed.ImportPath, u.failure.file, u.failure.line, u.failure.text})
}

func (w *writer) record(kind string, content any) error {
	return w.output.Encode(map[string]any{kind: content})
}

func (w *writer) number(f *function) int {
	if f.method != nil {
		f = w.program.interfaces.first(f)
	}
	number, isKnown := w.numbers[f]
	if !isKnown {
		number = len(w.order)
		w.numbers[f] = number
		w.order = append(w.order, f)
	}
	return number
}

func (w *writer) function(number int, f *function) error {
	if err := w.record("function", w.functionRecord(f)); err != nil {
		return err
	}
	for _, call := range f.calls {
		record := callRecord{
			Caller:  number,
			Name:    call.name,
			Line:    call.line,
			Text:    call.text,
			Target:  w.value(call.target, f),
			Ignored: call.ignored,
		}
		if record.Name == "" {
			record.Name = call.target.functions[0].fullName()
		}
		for _, argument := range call.arguments {
			record.Arguments = append(record.Arguments, argumentRecord{argument.position, w.value(argument.value, f)})
		}
		if err := w.record("call", record); err != nil {
			return err
		}
	}
	for _, stored := range f.stored {
		value := w.value(stored.value, f)
		if !stored.isKept(len(value.Functions)+len(value.Parameters)+len(value.Results) > 0) {
			continue
		}
		if err := w.record("stored", storedRecord{number, stored.into, stored.path, stored.position, stored.line, stored.text, value, stored.ignored}); err != nil {
			return err
		}
	}
	return nil
}

func (w *writer) functionRecord(f *function) functionRecord {
	record := functionRecord{Name: f.fullName(), Package: f.path, Origin: f.origin, File: f.place.file, Line: f.place.line}
	if f.container != nil {
		container := w.number(f.container)
		record.Container = &container
	}
	if f.origin == own && f.signature != nil {
		for i := range f.signature.Params().Len() {
			record.Parameters = append(record.Parameters, namesOf(f.signature.Params().At(i).Type()))
		}
	}
	if f.method != nil {
		w.describeMethod(&record, f.method)
		implementations := w.numbersOf(w.program.implementations(f))
		record.Implementations = &implementations
	}
	return record
}

func (w *writer) describeMethod(record *functionRecord, method *interfaceMethod) {
	record.Interface = types.TypeString(method.of, nil)
	if path := method.object.Pkg(); path != nil {
		u := w.program.byPath[path.Path()]
		place := u.place(method.object.Pos())
		record.Package, record.Origin, record.File, record.Line = path.Path(), u.origin, place.file, place.line
	}
}

func namesOf(t types.Type) []string {
	names := []string{types.TypeString(t, nil)}
	for alias, _ := t.(*types.Alias); alias != nil; alias, _ = alias.Rhs().(*types.Alias) {
		names = append(names, types.TypeString(alias.Rhs(), nil))
	}
	return names
}

func (w *writer) numbersOf(functions []*function) []int {
	numbers := make([]int, 0, len(functions))
	for _, f := range functions {
		numbers = append(numbers, w.number(f))
	}
	slices.Sort(numbers)
	return slices.Compact(numbers)
}

func (w *writer) value(held value, caller *function) valueRecord {
	functions, results := slices.Clone(held.functions), slices.Clone(held.results)
	record := valueRecord{Unknown: held.unknown}
	seen := map[*types.Var]bool{}
	for waiting := held.variables; len(waiting) > 0; {
		variable := waiting[0]
		waiting = waiting[1:]
		if seen[variable] {
			continue
		}
		seen[variable] = true
		if parameter, is := w.parameters[variable]; is && caller.isInside(parameter.function) {
			record.Parameters = append(record.Parameters, [2]int{w.number(parameter.function), parameter.position})
		} else if is && record.Unknown == "" {
			record.Unknown = "value"
		}
		for _, value := range w.holds[variable] {
			functions = append(functions, value.functions...)
			results = append(results, value.results...)
			waiting = append(waiting[:len(waiting):len(waiting)], value.variables...)
			if record.Unknown == "" {
				record.Unknown = value.unknown
			}
		}
	}
	record.Functions = w.numbersOf(functions)
	for _, result := range results {
		if pair := [2]int{w.number(result.function), result.position}; !slices.Contains(record.Results, pair) {
			record.Results = append(record.Results, pair)
		}
	}
	return record
}
