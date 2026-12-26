package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"strings"
)

type listedPackage struct {
	ImportPath string
	Dir        string
	Standard   bool
	DepOnly    bool
	GoFiles    []string
	Imports    []string
	ImportMap  map[string]string
	Module     *struct{ GoVersion string }
	Error      *struct{ Pos, Err string }
}

const listedFields = "-json=ImportPath,Dir,Standard,DepOnly,GoFiles,Imports,ImportMap,Module,Error"

func listPackages() ([]*listedPackage, error) {
	patterns, err := ownPatterns()
	if err != nil {
		return nil, err
	}
	output, message, err := goList(append([]string{"-e", "-deps", "-pgo=off", listedFields}, patterns...)...)
	if err != nil {
		return nil, err
	}
	var packages []*listedPackage
	hasOwnFiles := false
	decoder := json.NewDecoder(bytes.NewReader(output))
	for {
		listed := new(listedPackage)
		if err := decoder.Decode(listed); errors.Is(err, io.EOF) {
			break
		} else if err != nil {
			return nil, fmt.Errorf("go list gives wrong JSON: %w", err)
		}
		packages = append(packages, listed)
		hasOwnFiles = hasOwnFiles || !listed.DepOnly && len(listed.GoFiles) > 0
	}
	if !hasOwnFiles {
		return nil, fmt.Errorf("go list finds no Go package: %s", firstText(message, firstError(packages)))
	}
	return packages, nil
}

func ownPatterns() ([]string, error) {
	if hasFile("go.mod") || !hasFile("go.work") {
		return []string{"./..."}, nil
	}
	output, _, err := goList("-m", "-f", "{{.Dir}}")
	var patterns []string
	for _, folder := range strings.Split(strings.TrimSpace(string(output)), "\n") {
		patterns = append(patterns, folder+"/...")
	}
	return patterns, err
}

func hasFile(name string) bool {
	_, err := os.Stat(name)
	return err == nil
}

func goList(arguments ...string) (output []byte, message string, err error) {
	command := exec.Command("go", append([]string{"list"}, arguments...)...)
	command.Env = append(os.Environ(), "CGO_ENABLED=0")
	var messages bytes.Buffer
	command.Stderr = &messages
	output, err = command.Output()
	if err != nil {
		err = fmt.Errorf("go list cannot read the project: %s", firstText(messages.String(), err.Error()))
	}
	return output, messages.String(), err
}

func firstError(packages []*listedPackage) string {
	for _, listed := range packages {
		if listed.Error != nil {
			return listed.Error.Err
		}
	}
	return "the folder has no Go file"
}

func firstText(first, second string) string {
	if text := strings.TrimSpace(first); text != "" {
		return text
	}
	return second
}
