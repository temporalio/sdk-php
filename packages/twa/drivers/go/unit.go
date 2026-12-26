package main

import (
	"bytes"
	"errors"
	"fmt"
	"go/ast"
	"go/parser"
	"go/scanner"
	"go/token"
	"go/types"
	"os"
	"path/filepath"
	"strings"
)

const ignoreComment = "//workflowcheck:ignore"

type unit struct {
	program    *program
	listed     *listedPackage
	origin     string
	isRead     chan struct{}
	files      *token.FileSet
	types      *types.Package
	functions  map[*types.Func]*function
	variables  map[*types.Var]*function
	order      []*function
	holds      map[*types.Var][]value
	parameters map[*types.Var]parameter
	concrete   []types.Type
	failure    *failure
}

type failure struct {
	place
	text string
}

func newUnit(p *program, listed *listedPackage) *unit {
	origin := module
	if listed.Standard {
		origin = standard
	} else if !listed.DepOnly {
		origin = own
	}
	u := &unit{
		program:    p,
		listed:     listed,
		origin:     origin,
		isRead:     make(chan struct{}),
		files:      token.NewFileSet(),
		functions:  map[*types.Func]*function{},
		variables:  map[*types.Var]*function{},
		holds:      map[*types.Var][]value{},
		parameters: map[*types.Var]parameter{},
	}
	if listed.Error != nil {
		u.failure = &failure{listedPlace(listed.Error.Pos), listed.Error.Err}
	}
	return u
}

type source struct {
	syntax  *ast.File
	text    []byte
	ignored map[ast.Node]bool
}

func (u *unit) read() {
	if u.listed.ImportPath == "unsafe" {
		u.types = types.Unsafe
	}
	if u.types != nil || len(u.listed.GoFiles) == 0 {
		return
	}
	var sources []source
	var syntax []*ast.File
	for _, name := range u.listed.GoFiles {
		source, err := u.parse(filepath.Join(u.listed.Dir, name))
		if err != nil {
			u.fail(err)
		}
		if source.syntax != nil {
			sources = append(sources, source)
			syntax = append(syntax, source.syntax)
		}
	}
	info := &types.Info{
		Types:      map[ast.Expr]types.TypeAndValue{},
		Defs:       map[*ast.Ident]types.Object{},
		Uses:       map[*ast.Ident]types.Object{},
		Implicits:  map[ast.Node]types.Object{},
		Selections: map[*ast.SelectorExpr]*types.Selection{},
	}
	config := types.Config{Importer: u, Error: u.fail}
	if u.listed.Module != nil && u.listed.Module.GoVersion != "" {
		config.GoVersion = "go" + u.listed.Module.GoVersion
	}
	u.types, _ = config.Check(u.listed.ImportPath, u.files, syntax, info)
	u.declare(sources, info)
	for _, source := range sources {
		u.walk(source, info)
	}
}

func (u *unit) parse(path string) (source, error) {
	text, err := os.ReadFile(path)
	if err != nil {
		return source{}, err
	}
	hasIgnore := bytes.Contains(text, []byte(ignoreComment))
	mode := parser.SkipObjectResolution
	if hasIgnore {
		mode |= parser.ParseComments
	}
	syntax, err := parser.ParseFile(u.files, path, text, mode)
	result := source{syntax: syntax, text: text}
	if hasIgnore && syntax != nil {
		result.ignored = ignoredNodes(u.files, syntax)
	}
	return result, err
}

func ignoredNodes(files *token.FileSet, syntax *ast.File) map[ast.Node]bool {
	var groups []*ast.CommentGroup
	for _, group := range syntax.Comments {
		for _, comment := range group.List {
			if strings.HasPrefix(comment.Text, ignoreComment) {
				groups = append(groups, group)
				break
			}
		}
	}
	ignored := map[ast.Node]bool{}
	for node := range ast.NewCommentMap(files, syntax, groups) {
		ignored[node] = true
	}
	return ignored
}

func (u *unit) Import(path string) (*types.Package, error) {
	if mapped := u.listed.ImportMap[path]; mapped != "" {
		path = mapped
	}
	imported := u.program.byPath[path]
	if imported == nil || imported.types == nil {
		return nil, fmt.Errorf("the package %s is not there", path)
	}
	return imported.types, nil
}

func (u *unit) fail(err error) {
	if u.failure != nil {
		return
	}
	var wrongType types.Error
	var wrongSyntax scanner.ErrorList
	switch {
	case errors.As(err, &wrongType):
		u.failure = &failure{u.place(wrongType.Pos), wrongType.Msg}
	case errors.As(err, &wrongSyntax):
		position := wrongSyntax[0].Pos
		u.failure = &failure{place{u.fileName(position.Filename), position.Line, position.Column}, wrongSyntax[0].Msg}
	default:
		u.failure = &failure{text: err.Error()}
	}
}
