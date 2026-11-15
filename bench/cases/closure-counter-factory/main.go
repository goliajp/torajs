package main

import (
	"fmt"
	"os"
	"strconv"
)

//go:noinline
func makeCounter(start, step int64) func() int64 {
	c := start
	return func() int64 {
		c = c + step
		return c
	}
}

func main() {
	n, _ := strconv.ParseInt(os.Args[1], 10, 64)
	step, _ := strconv.ParseInt(os.Args[2], 10, 64)
	var total int64 = 0
	for i := int64(0); i < n; i++ {
		inc := makeCounter(i, step)
		inc()
		total = total + inc()
	}
	fmt.Println(total)
}
