package main

import (
	"fmt"
	"os"
	"strconv"
	"strings"
)

var last string

func rowLen(line string) int64 {
	var total int64 = 0
	for _, part := range strings.Split(line, ",") {
		t := strings.TrimSpace(part)
		total += int64(len(t))
		last = t
	}
	return total
}

func main() {
	var total int64 = 0
	n, _ := strconv.ParseInt(os.Args[1], 10, 64)
	for i := int64(0); i < n; i++ {
		total += rowLen("  alpha , beta , gamma , delta , epsilon , zeta  ")
	}
	fmt.Println(total)
	fmt.Println("[" + last + "]")
}
