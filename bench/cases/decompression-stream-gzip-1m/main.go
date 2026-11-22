// different: compress/gzip is Go's own inflate (and, for the one compression, deflate at level 6) implementation, not the one tr or bun runs; the decompressed bytes and the printed checksum are the same
package main

import (
	"bytes"
	"compress/gzip"
	"fmt"
	"os"
	"strconv"
	"strings"
)

func main() {
	n, _ := strconv.Atoi(os.Args[1])
	rounds, _ := strconv.Atoi(os.Args[2])
	words := []byte(strings.Join(strings.Split(os.Args[3], ","), " ") + " ")
	input := make([]byte, n)
	seed := int64(1)
	for at := 0; at < n; {
		seed = (seed * 48271) % 2147483647
		w := int(seed % int64(len(words)))
		for k := w; k < len(words) && at < n; k++ {
			input[at] = words[k]
			at++
			if words[k] == ' ' {
				break
			}
		}
	}
	var out bytes.Buffer
	zw, _ := gzip.NewWriterLevel(&out, 6)
	zw.Write(input)
	zw.Close()
	gz := out.Bytes()
	total := 0
	sum := uint32(0)
	buf := make([]byte, 16384)
	for r := 0; r < rounds; r++ {
		zr, _ := gzip.NewReader(bytes.NewReader(gz))
		for {
			m, err := zr.Read(buf)
			total += m
			for _, b := range buf[:m] {
				sum = sum*31 + uint32(b)
			}
			if err != nil {
				break
			}
		}
	}
	fmt.Println(total, sum)
}
