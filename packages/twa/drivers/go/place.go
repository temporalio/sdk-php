package main

import (
	"go/token"
	"os"
	"path"
	"path/filepath"
	"strconv"
	"strings"
)

type place struct {
	file         string
	line, column int
}

func (u *unit) place(position token.Pos) place {
	if !position.IsValid() {
		return place{}
	}
	found := u.files.PositionFor(position, false)
	return place{u.fileName(found.Filename), found.Line, found.Column}
}

func (u *unit) fileName(file string) string {
	if u.origin != own {
		return path.Join(u.listed.ImportPath, filepath.Base(file))
	}
	return fromProject(file)
}

func fromProject(file string) string {
	folder, err := os.Getwd()
	if err != nil {
		return file
	}
	if relative, err := filepath.Rel(folder, file); err == nil {
		return filepath.ToSlash(relative)
	}
	return file
}

func listedPlace(position string) place {
	parts := strings.Split(position, ":")
	if len(parts) < 2 {
		return place{}
	}
	line, _ := strconv.Atoi(parts[1])
	file := parts[0]
	if filepath.IsAbs(file) {
		file = fromProject(file)
	}
	return place{file: filepath.ToSlash(file), line: line}
}
