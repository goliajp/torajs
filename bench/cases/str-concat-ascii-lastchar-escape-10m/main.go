package main

import (
	"fmt"
	"os"
	"strconv"
)

func main() {
	n, _ := strconv.ParseInt(os.Args[1], 10, 64)
	heads := [2]string{os.Args[2], os.Args[3]}
	ring := make([]string, 8)
	var total int64 = 0
	for i := int64(0); i < n; i++ {
		// head + 'x' builds a fresh string of exactly the combined length
		s := heads[i&1] + "x"
		total += int64(s[len(s)-1])
		ring[i&7] = s
	}
	fmt.Println(total)
	fmt.Println(ring[(n-1)&7])
}
