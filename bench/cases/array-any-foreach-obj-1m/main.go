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

func forEach(xs []*Obj, f func(e *Obj)) {
	for _, e := range xs {
		f(e)
	}
}

func main() {
	n, _ := strconv.ParseInt(os.Args[1], 10, 64)
	// each element is its own heap object, as each { v } is in main.ts
	var xs []*Obj
	for i := int64(0); i < n; i++ {
		xs = append(xs, &Obj{v: i % 100})
	}
	var total int64 = 0
	forEach(xs, func(e *Obj) { total = total + e.v })
	fmt.Println(total, len(xs))
}
