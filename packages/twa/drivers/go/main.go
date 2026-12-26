package main

import (
	"bufio"
	"fmt"
	"io"
	"os"
)

func main() {
	output := bufio.NewWriterSize(os.Stdout, 1<<20)
	err := run(output, os.Args[1:])
	if err == nil {
		err = output.Flush()
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

func run(output io.Writer, variables []string) error {
	packages, err := listPackages()
	if err != nil {
		return err
	}
	program := newProgram(packages, variables)
	program.read()
	return program.write(output)
}
