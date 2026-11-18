// suppressed: each concat is stored to a package-level sink so the per-iteration string stays a heap allocation, as black_box keeps it in main.rs
package main

import (
	"fmt"
	"os"
	"strconv"
)

var sink string

func main() {
	prefix := "  Hello42 word  "
	n, _ := strconv.ParseInt(os.Args[1], 10, 64)
	tail := os.Args[2]
	var total int64 = 0
	for i := int64(0); i < n; i++ {
		// prefix + tail builds a fresh string of exactly the combined length
		s := prefix + tail
		sink = s
		total += int64(len(s))
	}
	fmt.Println(total)
}
