package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

type anyRecord struct {
	Function *functionRecord
	Call     *callRecord
	Stored   *storedRecord
	Error    *errorRecord
}

func enterProject(t *testing.T, project string) {
	t.Helper()
	folder, err := filepath.EvalSymlinks(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	files := strings.Split("\n"+strings.TrimSpace(project), "\n-- ")
	for _, file := range files[1:] {
		name, text, _ := strings.Cut(file, " --\n")
		path := filepath.Join(folder, name)
		if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(path, []byte(text+"\n"), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	enter(t, folder)
}

func enter(t *testing.T, folder string) {
	t.Helper()
	before, err := os.Getwd()
	if err != nil {
		t.Fatal(err)
	}
	if err := os.Chdir(folder); err != nil {
		t.Fatal(err)
	}
	t.Setenv("GOWORK", "off")
	t.Setenv("GOFLAGS", "")
	t.Setenv("GOPROXY", "off")
	t.Setenv("PWD", folder)
	t.Cleanup(func() { os.Chdir(before) })
}

func output(t *testing.T, variables ...string) string {
	t.Helper()
	var written bytes.Buffer
	if err := run(&written, variables); err != nil {
		t.Fatal(err)
	}
	return written.String()
}

func parsed(t *testing.T, text string) []anyRecord {
	t.Helper()
	var records []anyRecord
	for _, line := range strings.Split(strings.TrimSpace(text), "\n")[1:] {
		var record anyRecord
		if err := json.Unmarshal([]byte(line), &record); err != nil {
			t.Fatal(err)
		}
		records = append(records, record)
	}
	return records
}

func expectRecords(t *testing.T, project, expected string, variables ...string) {
	t.Helper()
	enterProject(t, project)
	expectText(t, described(parsed(t, output(t, variables...))), expected)
}

func expectText(t *testing.T, actual, expected string) {
	t.Helper()
	if actual, expected = strings.TrimSpace(actual), strings.TrimSpace(expected); actual != expected {
		t.Errorf("the records are\n%s\n\nexpected\n%s", actual, expected)
	}
}

type description struct {
	functions []*functionRecord
	text      strings.Builder
}

func described(records []anyRecord) string {
	var d description
	for _, record := range records {
		if record.Function != nil {
			d.functions = append(d.functions, record.Function)
		}
	}
	for _, record := range records {
		switch {
		case record.Error != nil:
			fmt.Fprintf(&d.text, "error %s %s:%d %s\n", record.Error.Package, record.Error.File, record.Error.Line, record.Error.Text)
		case record.Function != nil:
			d.function(record.Function)
		case record.Call != nil && d.functions[record.Call.Caller].Origin != standard:
			d.call(record.Call)
		case record.Stored != nil && d.functions[record.Stored.Caller].Origin != standard:
			d.stored(record.Stored)
		}
	}
	return d.text.String()
}

func (d *description) function(f *functionRecord) {
	if f.Origin == standard {
		return
	}
	fmt.Fprintf(&d.text, "%s %s %s:%d", f.Origin, f.Name, f.File, f.Line)
	if f.Container != nil {
		fmt.Fprintf(&d.text, " in %s", d.functions[*f.Container].Name)
	}
	for _, names := range f.Parameters {
		fmt.Fprintf(&d.text, " <%s>", strings.Join(names, " = "))
	}
	if f.Implementations != nil {
		fmt.Fprintf(&d.text, " of %s is %s", f.Interface, d.names(*f.Implementations))
	}
	d.text.WriteString("\n")
}

func (d *description) call(call *callRecord) {
	fmt.Fprintf(&d.text, "    %d %s -> %s", call.Line, call.Name, d.value(call.Target))
	for _, argument := range call.Arguments {
		fmt.Fprintf(&d.text, " (%d: %s)", argument.Position, d.value(argument.valueRecord))
	}
	d.end(call.Text, call.Ignored)
}

func (d *description) stored(stored *storedRecord) {
	fmt.Fprintf(&d.text, "    %d stored into %s", stored.Line, stored.Into)
	if stored.Package != "" {
		fmt.Fprintf(&d.text, " of %s", stored.Package)
	}
	if stored.Position > 0 {
		fmt.Fprintf(&d.text, " %d", stored.Position)
	}
	fmt.Fprintf(&d.text, " %s", d.value(stored.Value))
	d.end(stored.Text, stored.Ignored)
}

func (d *description) end(text string, ignored bool) {
	if ignored {
		d.text.WriteString(" ignored")
	}
	if text != "" {
		fmt.Fprintf(&d.text, " | %s", text)
	}
	d.text.WriteString("\n")
}

func (d *description) names(functions []int) string {
	names := make([]string, len(functions))
	for i, f := range functions {
		names[i] = d.functions[f].Name
	}
	return "[" + strings.Join(names, ", ") + "]"
}

func (d *description) value(value valueRecord) string {
	var parts []string
	if len(value.Functions) > 0 {
		parts = append(parts, d.names(value.Functions))
	}
	for _, parameter := range value.Parameters {
		parts = append(parts, fmt.Sprintf("parameter %d of %s", parameter[1], d.functions[parameter[0]].Name))
	}
	for _, result := range value.Results {
		parts = append(parts, fmt.Sprintf("result %d of %s", result[1], d.functions[result[0]].Name))
	}
	if value.Unknown != "" {
		parts = append(parts, "unknown "+value.Unknown)
	}
	if len(parts) == 0 {
		return "nothing"
	}
	return strings.Join(parts, " + ")
}
