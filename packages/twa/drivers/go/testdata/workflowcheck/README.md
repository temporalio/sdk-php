The Go files are the test data of `contrib/tools/workflowcheck` in `temporalio/sdk-go`. Their license is MIT, see `LICENSE`.
The comments `// want` have the answers of `workflowcheck`. The file `should_skip.go` is not here, because the driver skips no file.

`workflowcheck` does not follow a call of a method of a generic type, for example `(*unique.canonMap[T]).LoadOrStore`. The records have these
calls. So `runtime.AddCleanup` is clean in our test, or `net/url.Parse` is bad.
