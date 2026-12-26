package main

import (
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"
)

type judge struct {
	bad         []string
	clean       []string
	closed      string
	runsNothing []string
	isRoot      func(*functionRecord) bool
	functions   []*functionRecord
	calls       []*callRecord
	red         map[int]bool
}

var constructReasons = map[string]string{
	goStatement:    "starts goroutine",
	channelSend:    "sends to channel",
	channelReceive: "receives from channel",
	channelRange:   "iterates over channel",
	mapRange:       "iterates over map",
}

func TestDeterminismOfWorkflowcheck(t *testing.T) {
	expectReasons(t, "determinism", "", map[string]string{"go.mod": "module a\n\ngo 1.23\n"}, judge{
		bad:         []string{"time.Now", "time.Sleep", "os.Stdout", "os.Stdin", "math/rand.globalRand", "crypto/rand.Reader", "a.BadVar", "a.BadCall", "(a.SomeInterface).BadCall"},
		clean:       []string{"fmt.Errorf", "fmt.Sprint", "fmt.Sprintf", "runtime.SetFinalizer", "runtime.AddCleanup", "(reflect.Value).Interface", "(*internal/godebug.Setting).Value", "a.IgnoredCall"},
		runsNothing: []string{"a.DeterministicWrapper"},
		isRoot:      func(f *functionRecord) bool { return !strings.HasPrefix(f.Name, "a.BadVar") },
	}, regexp.MustCompile(`(?m)^func (?:\([^)]*\) )?(\w+).*// want \w+:("(?:.*)")$`))
}

func TestWorkflowsOfWorkflowcheck(t *testing.T) {
	expectReasons(t, "workflow", "a", map[string]string{
		"a/go.mod":                  "module a\n\ngo 1.23\n\nrequire go.temporal.io/sdk v0.0.0\n\nreplace go.temporal.io/sdk => ../go.temporal.io/sdk\n",
		"go.temporal.io/sdk/go.mod": "module go.temporal.io/sdk\n\ngo 1.23\n",
	}, judge{
		bad:         []string{"time.Now", "time.Sleep", "os.Stdout", "os.Stderr", "os.Stdin", "math/rand.globalRand", "crypto/rand.Reader"},
		closed:      "go.temporal.io/sdk/workflow",
		runsNothing: []string{"go.temporal.io/sdk/workflow.SideEffect", "go.temporal.io/sdk/workflow.SideEffectWithOptions", "go.temporal.io/sdk/workflow.MutableSideEffect", "go.temporal.io/sdk/workflow.MutableSideEffectWithOptions"},
		isRoot: func(f *functionRecord) bool {
			return len(f.Parameters) > 0 && slices.Contains(f.Parameters[0], "go.temporal.io/sdk/workflow.Context")
		},
	}, regexp.MustCompile(`(?m)^func (Workflow\w+).*// want "a\.\w+ is non-deterministic, reason: (.*")$`))
}

func expectReasons(t *testing.T, data, folder string, modules map[string]string, j judge, wanted *regexp.Regexp) {
	t.Helper()
	project := t.TempDir()
	if err := os.CopyFS(project, os.DirFS(filepath.Join("testdata", "workflowcheck", data))); err != nil {
		t.Fatal(err)
	}
	for file, text := range modules {
		if err := os.WriteFile(filepath.Join(project, file), []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	enter(t, filepath.Join(project, folder))
	expected := map[string]string{}
	sources, _ := filepath.Glob("*.go")
	for _, source := range sources {
		text, err := os.ReadFile(source)
		if err != nil {
			t.Fatal(err)
		}
		for _, match := range wanted.FindAllStringSubmatch(string(text), -1) {
			reason, err := strconv.Unquote(`"` + strings.Trim(match[2], `"`) + `"`)
			if err != nil {
				t.Fatal(err)
			}
			expected[match[1]] = reason
		}
	}
	variables := []string{"a.BadVar", "os.Stdin", "os.Stdout", "os.Stderr", "math/rand.globalRand", "crypto/rand.Reader"}
	actual := j.reasons(parsed(t, output(t, variables...)))
	for name, reason := range expected {
		if !regexp.MustCompile("^(?:" + reason + ")$").MatchString(actual[name]) {
			t.Errorf("%s: the reason is %q, expected %q", name, actual[name], reason)
		}
	}
	for name, reason := range actual {
		if expected[name] == "" {
			t.Errorf("%s: the reason is %q, expected none", name, reason)
		}
	}
}

func (j *judge) reasons(records []anyRecord) map[string]string {
	for _, record := range records {
		if record.Function != nil {
			j.functions = append(j.functions, record.Function)
		}
		if record.Call != nil {
			j.calls = append(j.calls, record.Call)
		}
	}
	j.calls = slices.DeleteFunc(j.calls, func(call *callRecord) bool { return !j.counts(call) })
	j.spread()
	reasons := map[string]string{}
	for number, f := range j.functions {
		if f.Package == "a" && f.Container == nil && f.Implementations == nil && j.red[number] && j.isRoot(f) {
			reasons[f.Name[strings.LastIndex(f.Name, ".")+1:]] = j.reason(number)
		}
	}
	return reasons
}

func (j *judge) outermost(number int) int {
	for j.functions[number].Container != nil {
		number = *j.functions[number].Container
	}
	return number
}

func (j *judge) counts(call *callRecord) bool {
	caller := j.functions[j.outermost(call.Caller)]
	if call.Ignored || caller.Package == j.closed || slices.Contains(j.clean, caller.Name) || j.isGivenToACallThatRunsNothing(call.Caller) {
		return false
	}
	return len(call.Target.Functions) == 1 && j.functions[call.Target.Functions[0]].Name == call.Name
}

func (j *judge) isGivenToACallThatRunsNothing(number int) bool {
	return j.functions[number].Container != nil && slices.ContainsFunc(j.calls, func(call *callRecord) bool {
		return slices.Contains(j.runsNothing, call.Name) && slices.ContainsFunc(call.Arguments, func(argument argumentRecord) bool {
			return slices.Contains(argument.Functions, number)
		})
	})
}

func (j *judge) spread() {
	j.red = map[int]bool{}
	for number, f := range j.functions {
		j.red[number] = slices.Contains(j.bad, f.Name) || constructReasons[f.Name] != ""
	}
	for changed := true; changed; {
		changed = false
		for _, call := range j.calls {
			if caller := j.outermost(call.Caller); j.red[j.outermost(call.Target.Functions[0])] && !j.red[caller] {
				j.red[caller], changed = true, true
			}
		}
	}
}

func (j *judge) reason(number int) string {
	if slices.Contains(j.bad, j.functions[number].Name) {
		return "declared non-deterministic"
	}
	var direct, samePackage []string
	calls := slices.DeleteFunc(slices.Clone(j.calls), func(call *callRecord) bool {
		return j.outermost(call.Caller) != number || !j.red[call.Target.Functions[0]] || call.Target.Functions[0] == number
	})
	slices.SortStableFunc(calls, func(a, b *callRecord) int { return a.Line - b.Line })
	for _, call := range calls {
		called := j.functions[call.Target.Functions[0]]
		switch {
		case constructReasons[called.Name] != "":
			direct = append(direct, constructReasons[called.Name])
		case strings.HasSuffix(called.Name, ".BadVar") || strings.HasPrefix(called.Name, "os.") || called.Name == "crypto/rand.Reader":
			direct = append(direct, "accesses non-deterministic var "+called.Name)
		case called.Package == "a":
			samePackage = append(samePackage, fmt.Sprintf("calls non-deterministic function %s", called.Name))
		default:
			direct = append(direct, fmt.Sprintf("calls non-deterministic function %s", called.Name))
		}
	}
	return strings.Join(append(direct, samePackage...), ", ")
}
