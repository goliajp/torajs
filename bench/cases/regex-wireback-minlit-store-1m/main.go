// different: hand-written byte search for x; the match is a struct, not an array with index and input props
package main

import (
	"fmt"
	"os"
	"strconv"
	"strings"
)

type match struct {
	index int
	m0    string
	input string
}

// hand-written matcher for /x/, not a regex engine
func find(s string) *match {
	a := strings.IndexByte(s, 'x')
	if a < 0 {
		return nil
	}
	// the match array's group 0 is a fresh string in js too
	return &match{index: a, m0: strings.Clone(s[a : a+1]), input: s}
}

func sum(table []*match, count int) int64 {
	var t int64 = 0
	for j := 0; j < count; j++ {
		if m := table[j]; m != nil {
			t += int64(m.index + len(m.m0) + len(m.input))
		}
	}
	return t
}

func main() {
	n, _ := strconv.Atoi(os.Args[1])
	s := os.Args[2]
	table := make([]*match, 1024)
	var total int64 = 0
	for i := 0; i < n; i++ {
		table[i&1023] = find(s)
		if i&1023 == 1023 {
			total += sum(table, 1024)
		}
	}
	total += sum(table, n&1023)
	fmt.Println(total)
}
