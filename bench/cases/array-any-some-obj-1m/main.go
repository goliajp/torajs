// different: []*Obj has no per-element type tag and e.v is a fixed offset; main.ts reads an any element and looks the field up by name
package main

import (
	"fmt"
	"os"
	"strconv"
)

type Obj struct {
	v int64
}

func isNeg(e *Obj) bool {
	return e.v < 0
}

func some(xs []*Obj, f func(e *Obj) bool) bool {
	for _, e := range xs {
		if f(e) {
			return true
		}
	}
	return false
}

func main() {
	n, _ := strconv.ParseInt(os.Args[1], 10, 64)
	// each element is its own heap object, as each { v } is in main.ts
	var xs []*Obj
	for i := int64(0); i < n-1; i++ {
		xs = append(xs, &Obj{v: i % 100})
	}
	xs = append(xs, &Obj{v: -1})
	fmt.Println(some(xs, isNeg), len(xs))
}
