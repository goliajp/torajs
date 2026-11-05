package main

import (
	"fmt"
	"os"
	"strconv"
	"strings"
)

func rebuild(line string) int64 {
	out := []string{}
	for _, part := range strings.Split(line, ",") {
		out = append(out, part+"|")
	}
	var total int64 = 0
	for _, s := range out {
		total += int64(s[0]) + int64(len(s))
	}
	return total
}

func main() {
	var total int64 = 0
	n, _ := strconv.ParseInt(os.Args[1], 10, 64)
	line := os.Args[2]
	for i := int64(0); i < n; i++ {
		total += rebuild(line)
	}
	fmt.Println(total)
}
